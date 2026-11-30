//! Blocks, compiled code and safe callables (`corpus/PRIMITIVES.md` "Blocks, compiled code,
//! safe callables").

use mt_authority::Recipient;
use mt_bytecode::layout::{block, method};
use mt_core::layout::{block_closure, context, safe_callable, well_known_classes};
use mt_core::{Oop, Tag};
use mt_heap::{AllocRequest, Heap, Roots};
use mt_process::{Frame, FrameKind, Process};

use super::{PrimCall, PrimResult, fault, read_arguments};
use crate::capture::{self, CaptureSite, TemplateError};
use crate::placeholders::safe_callable_object;
use crate::placeholders::{
    association_object, global_names, pragma_object, primitive_declaration, safe_callable_template,
};
use crate::runtime::{rt_int, rt_set_slot, rt_slot, small};
use crate::{Interpreter, VmError};

type Out = Result<PrimResult, VmError>;

fn ret(v: Oop) -> Out {
    Ok(PrimResult::Return(v))
}

/// Whether `oop` is a `BlockClosure`. Since slice WS-K34 its activation
/// ([`Interpreter::activate_block`]) refuses one over a block or an outer context the runtime did
/// not make ([`VmError::ForgedClosure`], which the block primitives answer as a failure): a
/// `BlockClosure basicNew:` naming a `CompiledBlock basicNew:` ran bytecodes nothing verified
/// (§28.3), and a closure's copy given a forged outer context had the block's outer stores write
/// whatever that context's slots named. `safeCallableCreate` takes such a closure no more than any
/// capture does (`capture::resolve`). Since slice WS-K40 no program writes a closure's slots
/// ([`Interpreter::is_closure`]), so a closure's copy keeps the pair the runtime made.
fn is_block(interp: &Interpreter, heap: &Heap, oop: Oop) -> bool {
    interp.is_instance_of_well_known(heap, oop, well_known_classes::BLOCK_CLOSURE)
}

/// Signals an `Error` naming the refusal of a closure over a block or an outer context the runtime
/// did not make ([`VmError::ForgedClosure`]; slice WS-K34), before anything is read through them:
/// the method body's arity message would name a mismatch there was none of.
fn refuse_forged_closure(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    interp.signal_from_primitive(
        heap,
        process,
        call,
        "Error",
        "a closure over a block or a context the runtime did not make is not evaluated (§28.3)",
    )
}

/// `BlockClosure >> value` ... `value:value:value:value:` (arity from the sending method).
pub fn block_value(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let closure = call.receiver(process);
    if !is_block(interp, heap, closure) {
        return Ok(PrimResult::Fail);
    }
    match interp.activate_block(heap, process, closure, call.arity) {
        Ok(()) => {
            // ADR-029 A.2 (`level0-bound`): a block evaluated by `value:`.
            #[cfg(feature = "level0-bound")]
            crate::level0_bound::block_by_value(process);
            Ok(PrimResult::Pushed)
        }
        Err(VmError::WrongArity { .. }) => Ok(PrimResult::Fail),
        Err(VmError::ForgedClosure) => refuse_forged_closure(interp, heap, process, call),
        Err(e) => Err(e),
    }
}

/// `BlockClosure >> valueWithArguments:`.
pub fn block_value_with_arguments(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let (closure, array) = (call.receiver(process), call.arg(process, 0));
    if !is_block(interp, heap, closure)
        || !interp.is_instance_of_well_known(heap, array, well_known_classes::ARRAY)
    {
        return Ok(PrimResult::Fail);
    }
    let n = heap.len(array);
    if interp.block_arity(heap, closure) != Some(n) {
        return Ok(PrimResult::Fail);
    }
    // Through the barrier with the caller's authority, before the activation.
    let arguments = match read_arguments(interp, heap, process, array, n) {
        Ok(arguments) => arguments,
        Err(f) => return Ok(fault(interp, heap, process, call, f)),
    };
    // Slice WS-K34: a forged closure is refused before the arguments replace the Array.
    let closure = call.receiver(process);
    if !interp.is_runtime_closure(heap, closure) {
        return refuse_forged_closure(interp, heap, process, call);
    }
    process.stack.truncate(call.base);
    process.stack.extend(arguments);
    interp.activate_block(heap, process, closure, n)?;
    #[cfg(feature = "level0-bound")]
    crate::level0_bound::block_by_value(process);
    Ok(PrimResult::Pushed)
}

/// `BlockClosure >> numArgs`.
pub fn block_num_args(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    match interp.block_arity(heap, call.receiver(process)) {
        Some(n) => ret(small(n as i64)),
        None => Ok(PrimResult::Fail),
    }
}

/// `BlockClosure >> compiledBlock`.
pub fn block_compiled_block(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let closure = call.receiver(process);
    if !is_block(interp, heap, closure) {
        return Ok(PrimResult::Fail);
    }
    // Slice WS-K34: the block of a closure the runtime made, as every block row takes it; since
    // slice WS-K40 the read's bound refuses a closure without the slot (a `BlockClosure basicNew`).
    let Ok(cb) = rt_slot(heap, closure, block_closure::COMPILED_BLOCK) else {
        return Ok(PrimResult::Fail);
    };
    if !interp.is_runtime_block(heap, cb) {
        return Ok(PrimResult::Fail);
    }
    ret(cb)
}

fn compiled_block_slot(
    interp: &Interpreter,
    heap: &Heap,
    call: &PrimCall,
    process: &Process,
    slot: usize,
) -> Out {
    let cb = call.receiver(process);
    // Slice WS-K34: a block the runtime made, not a `CompiledBlock basicNew:` (whose slots name
    // whatever its maker stored), nor any object a method naming the primitive is sent to.
    if !interp.is_instance_of_well_known(heap, cb, well_known_classes::COMPILED_BLOCK)
        || !interp.is_runtime_code(heap, cb)
    {
        return Ok(PrimResult::Fail);
    }
    ret(rt_slot(heap, cb, slot)?)
}

/// `CompiledBlock >> numArgs`.
pub fn compiled_block_num_args(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    compiled_block_slot(interp, heap, call, process, block::NUM_ARGS)
}

/// `CompiledBlock >> method`.
pub fn compiled_block_method(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    compiled_block_slot(interp, heap, call, process, block::HOME_METHOD)
}

/// `CompiledBlock >> captureManifest`.
pub fn compiled_block_manifest(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    compiled_block_slot(interp, heap, call, process, block::MANIFEST)
}

fn method_slot(
    interp: &Interpreter,
    heap: &Heap,
    call: &PrimCall,
    process: &Process,
    slot: usize,
) -> Out {
    let m = call.receiver(process);
    // Slice WS-K34: a method the runtime made ([`Interpreter::is_runtime_code`]).
    if !interp.is_instance_of_well_known(heap, m, well_known_classes::COMPILED_METHOD)
        || !interp.is_runtime_code(heap, m)
    {
        return Ok(PrimResult::Fail);
    }
    ret(rt_slot(heap, m, slot)?)
}

/// `CompiledMethod >> selector`.
pub fn method_selector(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    method_slot(interp, heap, call, process, method::SELECTOR)
}

/// `CompiledMethod >> methodClass`.
pub fn method_class(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    method_slot(interp, heap, call, process, method::CLASS)
}

/// `CompiledMethod >> numArgs`.
pub fn method_num_args(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    method_slot(interp, heap, call, process, method::NUM_ARGS)
}

/// `CompiledMethod >> category`: the protocol Symbol from the source, or `nil`.
pub fn method_category(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    method_slot(interp, heap, call, process, method::CATEGORY)
}

/// `CompiledMethod >> sourceCode`: the source String, or `nil` in an image built without
/// sources.
pub fn method_source(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    method_slot(interp, heap, call, process, method::SOURCE)
}

/// `CompiledMethod >> primitiveName`: the name Symbol of the `PRIMITIVE` declaration, or `nil`
/// for a method without a `primitive:` pragma (the declaration itself stays runtime-protected).
pub fn method_primitive_name(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let m = call.receiver(process);
    // Slice WS-K34: a method the runtime made, whose declaration the name is read from.
    if !interp.is_instance_of_well_known(heap, m, well_known_classes::COMPILED_METHOD)
        || !interp.is_runtime_code(heap, m)
    {
        return Ok(PrimResult::Fail);
    }
    let declaration = rt_slot(heap, m, method::PRIMITIVE)?;
    if declaration.is_null() || declaration == interp.nil {
        return ret(interp.nil);
    }
    ret(rt_slot(
        heap,
        declaration,
        primitive_declaration::PLACEHOLDER_NAME,
    )?)
}

/// `CompiledMethod >> pragmas`: a fresh Array of `selector -> arguments` Associations.
pub fn method_pragmas(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let m = call.receiver(process);
    // Slice WS-K34: a method the runtime made, whose pragma objects the pairs are read from.
    if !interp.is_instance_of_well_known(heap, m, well_known_classes::COMPILED_METHOD)
        || !interp.is_runtime_code(heap, m)
    {
        return Ok(PrimResult::Fail);
    }
    let Some(association) = interp.global_class(heap, global_names::ASSOCIATION) else {
        return Ok(PrimResult::Fail);
    };
    let pragmas = rt_slot(heap, m, method::PRAGMAS)?;
    let count = if pragmas.is_null() || pragmas == interp.nil {
        0
    } else {
        heap.len(pragmas)
    };
    // The answer is the program's (fresh storage under a selected allocation lease, filled by
    // the rule of ADR-018 C.3); each pair is a value completed at once (C.2).
    let rule = interp.fill_rule(process);
    let result = interp.new_array(heap, process, count)?;
    let mark = interp.scratch.len();
    interp.scratch.push(result);
    for i in 0..count {
        let pair = interp.alloc_runtime_instance(heap, process, association, 0)?;
        let pragmas = rt_slot(heap, call.receiver(process), method::PRAGMAS)?;
        let pragma = rt_slot(heap, pragmas, i)?;
        let selector = rt_slot(heap, pragma, pragma_object::PLACEHOLDER_SELECTOR)?;
        let arguments = rt_slot(heap, pragma, pragma_object::PLACEHOLDER_ARGUMENTS)?;
        if heap.len(pair) < association_object::PLACEHOLDER_SLOT_COUNT {
            interp.scratch.truncate(mark);
            return Err(VmError::Layout("Association fields"));
        }
        rt_set_slot(heap, pair, association_object::PLACEHOLDER_KEY, selector)?;
        rt_set_slot(heap, pair, association_object::PLACEHOLDER_VALUE, arguments)?;
        if interp.values.complete(heap, pair).is_err() {
            interp.scratch.truncate(mark);
            return Ok(PrimResult::Fail);
        }
        let result = interp.scratch[mark];
        if let Err(e) = interp.fill_slot(heap, rule, result, i, pair) {
            interp.scratch.truncate(mark);
            return Err(e);
        }
    }
    let result = interp.scratch[mark];
    interp.scratch.truncate(mark);
    ret(result)
}

/// Whether `oop` is a `SafeCallable` the runtime made: since slice WS-K34 runtime-protected too,
/// as `safeCallableCreate` and structured execution allocate it — a `SafeCallable basicNew:`
/// would name any code to run and any template to read (§6.9.3, §28.3).
fn is_safe_callable(interp: &Interpreter, heap: &Heap, oop: Oop) -> bool {
    interp.is_instance_of_well_known(heap, oop, well_known_classes::SAFE_CALLABLE)
        && heap.tag(oop) == Tag::RUNTIME
}

/// `SafeCallable >> value` ... `value:value:value:` (§6.9.4–6.9.5).
pub fn safe_callable_value(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let callable = call.receiver(process);
    if !is_safe_callable(interp, heap, callable)
        || rt_int(heap, callable, safe_callable::ARITY)? != call.arity as i64
    {
        return Ok(PrimResult::Fail);
    }
    activate_safe_callable(interp, heap, process, call.arity)?;
    Ok(PrimResult::Pushed)
}

/// `SafeCallable >> valueWithArguments:`.
pub fn safe_callable_value_with_arguments(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let (callable, array) = (call.receiver(process), call.arg(process, 0));
    if !is_safe_callable(interp, heap, callable)
        || !interp.is_instance_of_well_known(heap, array, well_known_classes::ARRAY)
    {
        return Ok(PrimResult::Fail);
    }
    let n = heap.len(array);
    if rt_int(heap, callable, safe_callable::ARITY)? != n as i64 {
        return Ok(PrimResult::Fail);
    }
    // Through the barrier with the caller's authority, before the invocation.
    let arguments = match read_arguments(interp, heap, process, array, n) {
        Ok(arguments) => arguments,
        Err(f) => return Ok(fault(interp, heap, process, call, f)),
    };
    process.stack.truncate(call.base);
    process.stack.extend(arguments);
    activate_safe_callable(interp, heap, process, n)?;
    Ok(PrimResult::Pushed)
}

/// `SafeCallable >> numArgs`.
pub fn safe_callable_num_args(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let callable = call.receiver(process);
    if !is_safe_callable(interp, heap, callable) {
        return Ok(PrimResult::Fail);
    }
    ret(rt_slot(heap, callable, safe_callable::ARITY)?)
}

/// Builds a fresh private environment from the template (one synthetic `Context` per captured
/// scope level, chained through `OUTER`, `HOME` nil so no non-local return can target it) and
/// pushes the block activation over the callable and its `nargs` arguments. An independent
/// child's entry activation is this function on a one-shot template (ADR-011 D.1).
pub(crate) fn activate_safe_callable(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    nargs: usize,
) -> Result<(), VmError> {
    activate_safe_callable_for(interp, heap, process, nargs, None)
}

/// [`activate_safe_callable`] for a process other than the running one (`childCreate`'s child):
/// `creator`, the running process, stays rooted across the allocations (each is a GC point).
pub(crate) fn activate_safe_callable_for(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    nargs: usize,
    mut creator: Option<&mut Process>,
) -> Result<(), VmError> {
    let base = process.stack.len() - nargs;
    let callable = process.stack[base - 1];
    let template = rt_slot(heap, callable, safe_callable::TEMPLATE)?;
    let entries = if template.is_null() || template == interp.nil {
        0
    } else {
        heap.len(template) / safe_callable_template::PLACEHOLDER_STRIDE
    };
    let mut levels = 0usize;
    let mut width: Vec<usize> = Vec::new();
    for e in 0..entries {
        let level = rt_int(heap, template, e * 3)? as usize;
        let index = rt_int(heap, template, e * 3 + 1)? as usize;
        if level == 0 {
            return Err(VmError::Layout("safe callable template level 0"));
        }
        levels = levels.max(level);
        if width.len() < level {
            width.resize(level, 0);
        }
        width[level - 1] = width[level - 1].max(index + 1);
    }
    let class = interp.require_class(well_known_classes::CONTEXT)?;
    let mark = interp.scratch.len();
    // Outermost first so each level can point at the one outside it.
    for level in (0..levels).rev() {
        let request = AllocRequest::pointers(class, context::NAMED_SLOTS + width[level])
            .with_tag(Tag::RUNTIME);
        let ctx = match creator.as_deref_mut() {
            Some(creator) => {
                let mut roots: [&mut dyn Roots; 2] = [creator, &mut *process];
                interp.alloc_rooted(heap, &mut roots, request)?
            }
            None => interp.alloc(heap, process, request)?,
        };
        rt_set_slot(heap, ctx, context::PROCESS, process.object)?;
        if let Some(&outer) = interp.scratch.get(mark..).and_then(|s| s.last()) {
            rt_set_slot(heap, ctx, context::OUTER, outer)?;
        }
        rt_set_slot(heap, ctx, context::FRAME_ID, small(-1))?;
        rt_set_slot(heap, ctx, context::GENERATION, small(0))?;
        interp.scratch.push(ctx);
    }
    // scratch[mark + k] is the context for level `levels - k`.
    let callable = process.stack[base - 1];
    let template = rt_slot(heap, callable, safe_callable::TEMPLATE)?;
    for e in 0..entries {
        let level = rt_int(heap, template, e * 3)? as usize;
        let index = rt_int(heap, template, e * 3 + 1)? as usize;
        let value = rt_slot(heap, template, e * 3 + 2)?;
        let ctx = interp.scratch[mark + levels - level];
        rt_set_slot(heap, ctx, context::NAMED_SLOTS + index, value)?;
    }
    let outer = if levels == 0 {
        Oop::NULL
    } else {
        interp.scratch[mark + levels - 1]
    };
    interp.scratch.truncate(mark);
    let code = rt_slot(heap, callable, safe_callable::COMPILED_BLOCK)?;
    let receiver = rt_slot(heap, callable, safe_callable::RECEIVER)?;
    let num_args = rt_int(heap, code, block::NUM_ARGS)?;
    if num_args != nargs as i64 {
        return Err(VmError::WrongArity {
            expected: num_args as u16,
            actual: nargs as u16,
        });
    }
    let num_temps = rt_int(heap, code, block::NUM_TEMPS)? as u16;
    let bytecodes = rt_slot(heap, code, block::BYTECODES)?;
    let nil = interp.nil;
    for _ in nargs..num_temps as usize {
        process.stack.push(nil);
    }
    let mut frame = Frame::new(FrameKind::Block, code, base, num_temps, receiver);
    frame.bytecodes = bytecodes;
    frame.outer = outer;
    // The measuring build `interp-stats` (slice WS-J0A): a safe callable's activation.
    #[cfg(feature = "interp-stats")]
    crate::interp_stats::count(crate::interp_stats::Counter::BlockActivations);
    process.push_frame(frame);
    Ok(())
}

/// `BlockClosure >> asSafeCallableUnder:` (and `asSafeCallable`, ADR-013; §6.9.3, §6.9.6,
/// §6.9.9): resolves the block's manifest against the plan's snapshot entries
/// ([`capture::resolve_plan`]), rejects a lexical non-local return and every inadmissible
/// capture while building the immutable template
/// ([`capture::build_template`] with [`Recipient::Repeated`] — a safe callable is repeatedly
/// shareable — and `reject_nlr`), and allocates the `SafeCallable`. Any rejection fails into
/// `InvalidCapture`; a `SharedReference` capture keeps its mode (F-34.3-147). WS-A's
/// `childCreate` runs the same two calls with `Recipient::Child(pid)` and `reject_nlr == false`.
pub fn safe_callable_create(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let (closure, plan) = (call.receiver(process), call.arg(process, 0));
    if !is_block(interp, heap, closure) {
        return Ok(PrimResult::Fail);
    }
    // Every rejection is `InvalidCapture` (§6.9.9), its text naming the capture and the fix
    // (slice A13).
    let plan = match capture::resolve_plan(interp, heap, closure, plan)? {
        Ok(plan) => plan,
        Err(error) => {
            let text = capture::plan_failure_text(heap, CaptureSite::SafeCallable, error);
            return interp.signal_well_known_from_primitive(
                heap,
                process,
                call,
                well_known_classes::INVALID_CAPTURE,
                &text,
            );
        }
    };
    let built = match capture::build_template(
        interp,
        heap,
        process,
        closure,
        &plan,
        Recipient::Repeated,
        true,
    )? {
        Ok(built) => built,
        Err(TemplateError::Boundary(violation, captured)) => {
            let text = capture::boundary_failure_text(
                interp,
                heap,
                CaptureSite::SafeCallable,
                violation,
                captured,
            );
            return interp.signal_well_known_from_primitive(
                heap,
                process,
                call,
                well_known_classes::INVALID_CAPTURE,
                &text,
            );
        }
        Err(TemplateError::NonLocalReturn) => {
            return interp.signal_well_known_from_primitive(
                heap,
                process,
                call,
                well_known_classes::INVALID_CAPTURE,
                "the block cannot become a safe callable: it contains a non-local return (§6.9.6)",
            );
        }
    };
    ret(allocate_safe_callable(interp, heap, process, call, built)?)
}

/// Allocates the `SafeCallable` over a built template (§6.9.3): the compiled block, the
/// read-only `(level, index, value)` template, the validated receiver, the arity and the capture
/// names. `childCreate` uses the same object as the one-shot environment of an independent child
/// (ADR-011 D.1): its entry activation is [`activate_safe_callable`]. The receiver of `call` is
/// the block; the template's oops are rooted here across the allocation.
pub(crate) fn allocate_safe_callable(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    built: capture::BuiltTemplate,
) -> Result<Oop, VmError> {
    let mark = interp.scratch.len();
    interp.scratch.push(built.receiver);
    interp.scratch.push(built.template);
    interp.scratch.push(built.names);
    let class = interp.require_class(well_known_classes::SAFE_CALLABLE)?;
    let callable = interp.alloc(
        heap,
        process,
        AllocRequest::pointers(class, safe_callable_object::PLACEHOLDER_SLOT_COUNT)
            .with_tag(Tag::RUNTIME),
    )?;
    let (receiver, template, names) = (
        interp.scratch[mark],
        interp.scratch[mark + 1],
        interp.scratch[mark + 2],
    );
    interp.scratch.truncate(mark);
    let closure = call.receiver(process);
    let cb = rt_slot(heap, closure, block_closure::COMPILED_BLOCK)?;
    let arity = rt_slot(heap, cb, block::NUM_ARGS)?;
    rt_set_slot(heap, callable, safe_callable::COMPILED_BLOCK, cb)?;
    rt_set_slot(heap, callable, safe_callable::TEMPLATE, template)?;
    rt_set_slot(heap, callable, safe_callable::RECEIVER, receiver)?;
    rt_set_slot(heap, callable, safe_callable::ARITY, arity)?;
    rt_set_slot(
        heap,
        callable,
        safe_callable_object::PLACEHOLDER_CAPTURE_NAMES,
        names,
    )?;
    Ok(callable)
}

/// `SafeCallable >> captureNames` (§6.9.7): the names of the copied immutable bindings and the
/// snapshotted cells, never `self` or an omitted binding.
pub fn safe_callable_capture_names(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let callable = call.receiver(process);
    if !is_safe_callable(interp, heap, callable)
        || heap.len(callable) <= safe_callable_object::PLACEHOLDER_CAPTURE_NAMES
    {
        return Ok(PrimResult::Fail);
    }
    let names = rt_slot(
        heap,
        callable,
        safe_callable_object::PLACEHOLDER_CAPTURE_NAMES,
    )?;
    if names.is_null() || names == interp.nil {
        return ret(interp.new_array(heap, process, 0)?);
    }
    let len = heap.len(names);
    ret(interp.copy_array(heap, process, names, len)?)
}
