//! Globals, the transcript, the compiler and the host operations (`corpus/PRIMITIVES.md`
//! "System"; `corpus/Web-Server/PRIMITIVES.md`).

use mt_authority::{AccessFault, Denied, read_bytes};
use mt_core::layout::{
    IMAGE_SHARED_TAG, class_object, global_binding, globals_table, special_objects,
    well_known_classes,
};
use mt_core::{Format, Oop, Pid, Tag};
use mt_heap::{AllocRequest, Heap, Roots};
use mt_process::{FaultCompletion, Marker, Process, WaitReason};

use super::{PrimCall, PrimResult, fault, int_arg};
use crate::placeholders::global_names;
use crate::runtime::{
    declares_var, rt_binding_value, rt_int, rt_set_slot, rt_slot, small, special,
};
use crate::send::activate_method;
use crate::traits::{CompileRequest, NullHost};
use crate::transactions::Mode;
use crate::{Interpreter, VmError};

type Out = Result<PrimResult, VmError>;

fn is_symbol(interp: &Interpreter, heap: &Heap, oop: Oop) -> bool {
    interp.is_instance_of_well_known(heap, oop, well_known_classes::SYMBOL)
}

/// Index of `key` in the globals table.
fn global_index(interp: &Interpreter, heap: &Heap, key: Oop) -> Result<Option<usize>, VmError> {
    let globals = special(heap, interp, special_objects::GLOBALS)?;
    let keys = rt_slot(heap, globals, globals_table::KEYS)?;
    let size = rt_int(heap, globals, globals_table::SIZE)? as usize;
    for i in 0..size {
        if rt_slot(heap, keys, i)? == key {
            return Ok(Some(i));
        }
    }
    Ok(None)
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
    let (key, value) = (call.arg(process, 0), call.arg(process, 1));
    if !is_symbol(interp, heap, key) {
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
    // The code-modification boundary (§28.3, ADR-015 H7): the binding and larger tables are
    // allocated first, then the table is re-read and changed with the world stopped, so no worker
    // reads a global half rebound or a table half shifted; preparation made stale by another
    // worker's change meanwhile is done again.
    loop {
        let mark = interp.scratch.len();
        if global_index(interp, heap, call.arg(process, 0))?.is_none() {
            let array_class = interp.require_class(well_known_classes::ARRAY)?;
            let binding = interp.alloc(
                heap,
                process,
                AllocRequest::pointers(array_class, global_binding::SLOT_COUNT)
                    .with_tag(Tag(IMAGE_SHARED_TAG)),
            )?;
            rt_set_slot(heap, binding, global_binding::KEY, call.arg(process, 0))?;
            rt_set_slot(heap, binding, global_binding::VALUE, call.arg(process, 1))?;
            // The inline orec of the binding's VALUE starts `Unlocked(0)` (layout version 7;
            // ADR-019 A.2): a sealed binding's is never read.
            rt_set_slot(
                heap,
                binding,
                global_binding::OREC,
                small(global_binding::OREC_UNLOCKED_ZERO),
            )?;
            // A global created at run time is sealed when bound (ADR-014 §3).
            heap.set_tag(binding, Tag::IMMUTABLE);
            interp.scratch.push(binding);
            let globals = special(heap, interp, special_objects::GLOBALS)?;
            let size = rt_int(heap, globals, globals_table::SIZE)? as usize;
            if size >= heap.len(rt_slot(heap, globals, globals_table::KEYS)?) {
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
        }
        let mut stop = interp.stop_world(heap, process);
        let (key, value) = (call.arg(process, 0), call.arg(process, 1));
        let globals = special(&stop, interp, special_objects::GLOBALS)?;
        let mut keys = rt_slot(&stop, globals, globals_table::KEYS)?;
        let mut bindings = rt_slot(&stop, globals, globals_table::BINDINGS)?;
        if let Some(i) = global_index(interp, &stop, key)? {
            let binding = rt_slot(&stop, bindings, i)?;
            rebind(&mut stop, binding, value);
            interp.bump_code_epoch();
            drop(stop);
            interp.scratch.truncate(mark);
            return Ok(PrimResult::Return(value));
        }
        if interp.scratch.len() == mark {
            // Another worker removed the binding meanwhile: prepare one.
            drop(stop);
            continue;
        }
        let binding = interp.scratch[mark];
        let size = rt_int(&stop, globals, globals_table::SIZE)? as usize;
        if size >= stop.len(keys) {
            let prepared = (interp.scratch.len() == mark + 3)
                .then(|| (interp.scratch[mark + 1], interp.scratch[mark + 2]))
                .filter(|(k, _)| stop.len(*k) > size);
            let Some((larger_keys, larger_bindings)) = prepared else {
                drop(stop);
                interp.scratch.truncate(mark);
                continue;
            };
            for i in 0..size {
                let (k, b) = (rt_slot(&stop, keys, i)?, rt_slot(&stop, bindings, i)?);
                rt_set_slot(&mut stop, larger_keys, i, k)?;
                rt_set_slot(&mut stop, larger_bindings, i, b)?;
            }
            rt_set_slot(&mut stop, globals, globals_table::KEYS, larger_keys)?;
            rt_set_slot(&mut stop, globals, globals_table::BINDINGS, larger_bindings)?;
            (keys, bindings) = (larger_keys, larger_bindings);
        }
        // The builder leaves KEYS sorted by byte order; keep it that way.
        let name = crate::runtime::rt_bytes(&stop, key)?.to_vec();
        let mut at = size;
        for i in 0..size {
            let k = rt_slot(&stop, keys, i)?;
            if crate::runtime::rt_bytes(&stop, k)? > name.as_slice() {
                at = i;
                break;
            }
        }
        for i in (at..size).rev() {
            let (k, b) = (rt_slot(&stop, keys, i)?, rt_slot(&stop, bindings, i)?);
            rt_set_slot(&mut stop, keys, i + 1, k)?;
            rt_set_slot(&mut stop, bindings, i + 1, b)?;
        }
        rt_set_slot(&mut stop, keys, at, key)?;
        rt_set_slot(&mut stop, bindings, at, binding)?;
        rt_set_slot(
            &mut stop,
            globals,
            globals_table::SIZE,
            small(size as i64 + 1),
        )?;
        interp.bump_code_epoch();
        drop(stop);
        interp.scratch.truncate(mark);
        return Ok(PrimResult::Return(call.arg(process, 1)));
    }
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
    let stop = interp.stop_world(heap, process);
    let class = call.receiver(process);
    let metaclass = interp.class_of(&stop, class)?;
    let declarations = match interp.scratch.get(mark).copied() {
        Some(fresh) => {
            stop.set_slot(metaclass, class_object::CLASS_SIDE_DECLARATIONS, fresh);
            fresh
        }
        None => rt_slot(&stop, metaclass, class_object::CLASS_SIDE_DECLARATIONS)?,
    };
    let bindings = rt_slot(&stop, class, class_object::CLASS_VARIABLES)?;
    if bindings.is_reference()
        && bindings != interp.nil
        && stop.format(bindings) == Format::Pointers
    {
        for i in 0..stop.len(bindings) {
            let binding = rt_slot(&stop, bindings, i)?;
            let key = rt_slot(&stop, binding, global_binding::KEY)?;
            let declared_var = declares_var(&stop, declarations, key, interp.selectors.var_form);
            if !declared_var {
                stop.set_tag(binding, Tag::IMMUTABLE);
            }
        }
    }
    stop.set_tag(declarations, Tag::IMMUTABLE);
    drop(stop);
    interp.scratch.truncate(mark);
    Ok(PrimResult::Return(call.receiver(process)))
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
        let epoch = interp.code_epoch().min(1 << 60) as i64;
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
    interp.host.transcript_write(&bytes);
    Ok(PrimResult::Return(call.receiver(process)))
}

/// `TranscriptStream >> flush`.
pub fn transcript_flush(
    interp: &mut Interpreter,
    _: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    interp.host.transcript_flush();
    Ok(PrimResult::Return(call.receiver(process)))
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
    fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        for r in self.0.iter_mut() {
            r.trace(visitor);
        }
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
/// source that is not a String, a scope that is neither a class nor a metaclass object, a
/// category that is neither a Symbol nor `nil`, and a host without a compiler. Reflective
/// modification, forbidden in a transaction (§28.3): the effect gate signals
/// `TransactionEffectError` before the primitive runs, and the primitive fails if reached.
pub fn compiler_compile(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let source = call.arg(process, 0);
    let scope = call.arg(process, 1);
    let category = call.arg(process, 2);
    if !interp.is_instance_of_well_known(heap, source, well_known_classes::STRING)
        || process.txn.is_some()
    {
        return Ok(PrimResult::Fail);
    }
    let is_behavior = interp.is_class_object(heap, scope)
        || interp.is_instance_of_well_known(heap, scope, well_known_classes::METACLASS);
    if !is_behavior {
        return Ok(PrimResult::Fail);
    }
    let category = if category == interp.nil {
        None
    } else if interp.is_instance_of_well_known(heap, category, well_known_classes::SYMBOL) {
        Some(String::from_utf8_lossy(heap.bytes(category)).into_owned())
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
    let rule = interp.fill_rule(process);
    let result = interp.new_array(heap, process, warnings.len())?;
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
/// authority, before the host runs. The bytes of `netWrite` and the path of `fileRead` are the
/// only argument contents a host operation reads ([`crate::traits::Host::net_operation`]), and
/// the host has no authority context, so the primitive is their barrier (§4.1, ADR-002): an
/// argument another principal owns fails with `OwnershipError` before anything is read or
/// submitted.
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
/// H.2), each unit one shared access; every other argument as itself. The copies are allocated in
/// the process's home region (the runtime's objects, ADR-018 C.2), each a GC point: the caller
/// has authorized the arguments ([`authorize_host_arguments`]) and holds nothing across.
fn host_arguments(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<Vec<Oop>, VmError> {
    let mark = interp.scratch.len();
    for i in 0..call.arity {
        let arg = call.arg(process, i);
        if !(arg.is_reference()
            && heap.format(arg) == Format::Bytes
            && mt_authority::shares(&interp.authority, heap, arg))
        {
            continue;
        }
        let bytes = mt_authority::bytes_in_trusted(
            &mut mt_authority::Plain,
            &interp.authority,
            heap,
            arg,
            mt_authority::Trusted::primitive(),
        )
        .map_err(|_| VmError::Layout("host argument bytes"))?
        .into_owned();
        let class = heap.class_index(arg);
        let tag = interp.runtime_tag(process)?;
        let copy = interp.alloc(
            heap,
            process,
            AllocRequest::bytes(class, bytes.len())
                .with_tag(tag)
                .for_runtime(),
        )?;
        heap.set_bytes(copy, &bytes);
        interp.scratch.push(small(i as i64));
        interp.scratch.push(copy);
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
    Ok(args)
}

/// The synchronous `Web-*` host primitives: forwarded to `Host::net_operation` by name; a
/// declined operation fails into the method body. A byte-object argument the process may not
/// read fails with `OwnershipError` first ([`authorize_host_arguments`]); a shared one is handed
/// over as a copy read through the mode ([`host_arguments`]).
pub fn host_operation(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    if let Err(f) = authorize_host_arguments(interp, heap, process, call) {
        return Ok(fault(interp, heap, process, call, f));
    }
    let args = host_arguments(interp, heap, process, call)?;
    let name = call.name;
    let result = with_host(interp, heap, process, |host, heap, roots| {
        host.net_operation(heap, roots, name, &args)
    });
    Ok(match result {
        Ok(v) => PrimResult::Return(v),
        Err(_) => PrimResult::Fail,
    })
}

/// The blocking-service primitives (`netAccept`, `netRead`, `netWrite`, `fileRead`; ADR-011
/// B.3): submitted, not performed. The first execution submits through `Host::submit`, records
/// the service against the process and parks on `WaitReason::Service`; the re-executed send
/// finds `last_wait == Service(id)`, takes the completion and answers. A host without a pool
/// (`submit` unsupported) and a process outside the scheduler fall back to the synchronous
/// `net_operation`. The arguments are authorized before the first submission
/// ([`authorize_host_arguments`]); the host copies what it needs into the operation then, so
/// the re-executed send reads no argument.
pub fn host_service(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let pid = Pid(process.pid);
    if let Some(WaitReason::Service(id)) = process.last_wait {
        process.last_wait = None;
        let completion = with_host(interp, heap, process, |host, heap, roots| {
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
    let args = host_arguments(interp, heap, process, call)?;
    let name = call.name;
    if interp.sched.slot(pid).is_some() {
        let submitted = with_host(interp, heap, process, |host, heap, roots| {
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
