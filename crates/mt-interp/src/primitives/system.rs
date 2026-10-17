//! Globals, the transcript, the compiler and the host operations (`corpus/PRIMITIVES.md`
//! "System"; `corpus/Web-Server/PRIMITIVES.md`).

use mt_authority::{AccessFault, Denied, read_bytes};
use mt_core::layout::{
    IMAGE_SHARED_TAG, global_binding, globals_table, special_objects, well_known_classes,
};
use mt_core::{Oop, Pid, Tag};
use mt_heap::{AllocRequest, Heap, Roots};
use mt_process::{FaultCompletion, Marker, Process, WaitReason};

use super::{PrimCall, PrimResult, fault, int_arg};
use crate::placeholders::global_names;
use crate::runtime::{rt_int, rt_set_slot, rt_slot, small, special};
use crate::send::activate_method;
use crate::traits::{CompileRequest, NullHost};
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

/// `SystemDictionary >> primAt:`.
pub fn global_at(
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
    Ok(PrimResult::Return(rt_slot(
        heap,
        binding,
        global_binding::VALUE,
    )?))
}

/// `SystemDictionary >> at:put:` (§1.10, §28.3): binds or rebinds a global.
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
        return Ok(PrimResult::Fail);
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
            rt_set_slot(&mut stop, binding, global_binding::VALUE, value)?;
            interp.epoch_store_hook(0);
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

fn string_arg(
    interp: &mut Interpreter,
    heap: &Heap,
    process: &mut Process,
    oop: Oop,
) -> Result<Vec<u8>, AccessFault> {
    for _ in 0..2 {
        match read_bytes(&interp.authority, &mut process.authority, heap, oop) {
            Ok(b) => return Ok(b.to_vec()),
            Err(Denied::Retry) => continue,
            Err(Denied::Fault(f)) => return Err(f),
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
    let Ok(method) = compiled else {
        return Ok(PrimResult::Fail);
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

/// The synchronous `Web-*` host primitives: forwarded to `Host::net_operation` by name; a
/// declined operation fails into the method body.
pub fn host_operation(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let args: Vec<Oop> = (0..=call.arity)
        .map(|i| process.stack[call.base - 1 + i])
        .collect();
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
/// `net_operation`.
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
    let args: Vec<Oop> = (0..=call.arity)
        .map(|i| process.stack[call.base - 1 + i])
        .collect();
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
/// clock — virtual in reference mode, so the sleep ends when nothing else can run. A process
/// outside the scheduler sleeps synchronously through the host.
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
