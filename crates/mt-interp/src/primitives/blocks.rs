//! Blocks, compiled code and safe callables (`corpus/PRIMITIVES.md` "Blocks, compiled code,
//! safe callables").

use mt_authority::Recipient;
use mt_bytecode::layout::{block, method};
use mt_core::layout::{block_closure, environment, safe_callable, well_known_classes};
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
        "a closure over a block or a context the runtime did not make is not evaluated",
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
    if !is_block(interp, heap, closure) || !interp.is_array(heap, array) {
        return Ok(PrimResult::Fail);
    }
    // The Array's size as Smalltalk sees it (RV-PF6's finding 3: `basicResize:` may have shrunk
    // it; `Interpreter::logical_len`).
    let n = interp.logical_len(heap, array);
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
    let (result, rule) = interp.new_array_to_fill(heap, process, count)?;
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
    if !is_safe_callable(interp, heap, callable) || !interp.is_array(heap, array) {
        return Ok(PrimResult::Fail);
    }
    // The Array's size as Smalltalk sees it (RV-PF6's finding 3: `basicResize:` may have shrunk
    // it; `Interpreter::logical_len`).
    let n = interp.logical_len(heap, array);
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

/// Pushes the block activation over the callable and its `nargs` arguments, in the callable's
/// shared environment when it has one ([`safe_callable::ENVIRONMENT`]; slice WS-K91), else in a
/// fresh private environment built from the template ([`build_environment`]). An independent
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
    creator: Option<&mut Process>,
) -> Result<(), VmError> {
    let base = process.stack.len() - nargs;
    let callable = process.stack[base - 1];
    // Slice WS-K91: a callable over immutable bindings only runs every invocation in the one
    // read-only environment built at its construction — nothing is allocated here.
    let outer = match shared_environment(interp, heap, callable)? {
        Some(environment) => environment,
        None => {
            let template = rt_slot(heap, callable, safe_callable::TEMPLATE)?;
            let mark = interp.scratch.len();
            interp.scratch.push(template);
            let built = build_environment(interp, heap, process, creator, mark, false);
            interp.scratch.truncate(mark);
            built?
        }
    };
    // Re-read: building the environment allocated (each allocation a GC point).
    let callable = process.stack[base - 1];
    let code = rt_slot(heap, callable, safe_callable::COMPILED_BLOCK)?;
    let receiver = rt_slot(heap, callable, safe_callable::RECEIVER)?;
    let num_args = rt_int(heap, code, block::NUM_ARGS)?;
    if num_args != nargs as i64 {
        return Err(VmError::WrongArity {
            expected: num_args as u32,
            actual: nargs as u32,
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
    // Its home is an activation of the process that made the block, which no return from here
    // reaches (§5.4; §6.8.8 "Boundary invocation does not rehome a block's non-local returns"):
    // `nil`, dead for this block and, through its context, for every block made in it. Left
    // `Oop::NULL` it would read as a method's frame, its own home, and a `^` in such a block would
    // end the child's body as if it had answered.
    frame.home = nil;
    // The measuring build `interp-stats` (slice WS-J0A): a safe callable's activation.
    #[cfg(feature = "interp-stats")]
    crate::interp_stats::count(crate::interp_stats::Counter::BlockActivations);
    process.push_frame(frame);
    Ok(())
}

/// The shared environment of `callable` (slice WS-K91), or `None` when its invocations build their
/// own: the slot is `nil`, or the object predates it — a callable of five slots, hand-built or
/// of an image an earlier binary wrote (ADR-005's amendment of WS-K91), reads as having none.
/// Only the runtime fills the slot ([`allocate_safe_callable`], `structured_callable`); a
/// `SafeCallable` no runtime made is refused before an activation ([`is_safe_callable`], WS-K34).
fn shared_environment(
    interp: &Interpreter,
    heap: &Heap,
    callable: Oop,
) -> Result<Option<Oop>, VmError> {
    if heap.len(callable) <= safe_callable::ENVIRONMENT {
        return Ok(None);
    }
    let environment = rt_slot(heap, callable, safe_callable::ENVIRONMENT)?;
    Ok((!environment.is_null() && environment != interp.nil).then_some(environment))
}

/// Builds the environment of the template at `interp.scratch[template_slot]`: one synthetic
/// `Context` per captured scope level, chained through `OUTER`, `HOME` nil so that no non-local
/// return can target it, each captured value at its `(level, index)`. Answers the innermost
/// context, `Oop::NULL` for a template that captures nothing (nothing is allocated). Every
/// allocation is a GC point: the template is re-read from the scratch slot, `creator` (a child's
/// creator, the running process) and `process` stay rooted.
///
/// - `shared == false`: an invocation's fresh private environment (§6.9.4), `PROCESS` the
///   invoking `process`, as an activation has built one since M2.
/// - `shared == true` (slice WS-K91; [`capture::ResolvedPlan::shares_environment`]): the
///   environment every invocation of a callable over immutable bindings only runs in, built once
///   at construction beside the template, in the same allocation frame — inside a transaction's
///   attempt in its chunks, so that a retry or an abort discards it with the callable and its
///   template and a commit keeps it with them (§6.9.10, ADR-019 C.11). `PROCESS` stays `nil`: it
///   belongs to no process, and every reader of that slot answers "another process's" for it
///   (`home_status`, `live_frame_of_context`; `admit_foreign` and the `Context` primitives'
///   `foreign_context` too, except for a process without a `Process` object, the boot's, which
///   they answer "not foreign" before reading the slot) — though none reaches it, no closure or
///   frame having it as its own context. Once filled, each context is tagged read-only
///   (`Tag::VALUE`, as the template is): every store into it then faults (`rt_set_slot`,
///   `StoreOuterTemporary` through the mode, the compiled store's tag test), so that a store the
///   verifier's rule would have to have missed ends with an error instead of reaching the other
///   invocations. The read-only tag replaces the runtime-protected one, so the environment's
///   safety also rests on no program reaching it: a later optimisation that built closures over a
///   frame's `outer` (clean blocks) would find it refused as forged (`is_runtime_closure`).
pub(crate) fn build_environment(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    mut creator: Option<&mut Process>,
    template_slot: usize,
    shared: bool,
) -> Result<Oop, VmError> {
    let template = interp.scratch[template_slot];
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
    if levels == 0 {
        return Ok(Oop::NULL);
    }
    let class = interp.require_class(well_known_classes::VARIABLE_ENVIRONMENT)?;
    let mark = interp.scratch.len();
    let built = (|| -> Result<Oop, VmError> {
        // Outermost first so each level can point at the one outside it.
        for level in (0..levels).rev() {
            let mut request =
                AllocRequest::pointers(class, environment::NAMED_SLOTS + width[level])
                    .with_tag(Tag::RUNTIME);
            if shared {
                // A structure of the callable, as its template is (ADR-018 C.2): never charged
                // to an allocation lease.
                request = request.for_runtime();
            }
            let ctx = match creator.as_deref_mut() {
                Some(creator) => {
                    let mut roots: [&mut dyn Roots; 2] = [creator, &mut *process];
                    interp.alloc_rooted(heap, &mut roots, request)?
                }
                None => interp.alloc(heap, process, request)?,
            };
            if !shared {
                rt_set_slot(heap, ctx, environment::PROCESS, process.object)?;
            }
            if let Some(&outer) = interp.scratch.get(mark..).and_then(|s| s.last()) {
                rt_set_slot(heap, ctx, environment::OUTER, outer)?;
            }
            rt_set_slot(heap, ctx, environment::FRAME_ID, small(-1))?;
            rt_set_slot(heap, ctx, environment::GENERATION, small(0))?;
            interp.scratch.push(ctx);
        }
        // scratch[mark + k] is the context for level `levels - k`.
        let template = interp.scratch[template_slot];
        for e in 0..entries {
            let level = rt_int(heap, template, e * 3)? as usize;
            let index = rt_int(heap, template, e * 3 + 1)? as usize;
            let value = rt_slot(heap, template, e * 3 + 2)?;
            let ctx = interp.scratch[mark + levels - level];
            rt_set_slot(heap, ctx, environment::NAMED_SLOTS + index, value)?;
        }
        if shared {
            for k in 0..levels {
                heap.set_tag(interp.scratch[mark + k], Tag::VALUE);
            }
        }
        Ok(interp.scratch[mark + levels - 1])
    })();
    interp.scratch.truncate(mark);
    built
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
    if !is_block(interp, heap, call.receiver(process)) {
        return Ok(PrimResult::Fail);
    }
    if let Err(out) = crate::plans::own_plan(interp, heap, process, call, 0) {
        return out;
    }
    let (closure, plan) = (call.receiver(process), call.arg(process, 0));
    // Every rejection is `InvalidCapture` (§6.9.9), its text naming the capture and the fix
    // (slice A13), but that of a block the process may not read any more (§4.21.9).
    let site = CaptureSite::SafeCallable;
    let plan = match capture::resolve_plan(interp, heap, process, closure, plan, site)? {
        Ok(plan) => plan,
        Err(error) => {
            let text = capture::plan_failure_text(heap, site, error);
            return interp.signal_well_known_from_primitive(
                heap,
                process,
                call,
                error.signals(),
                &text,
            );
        }
    };
    // Slice WS-K91: a template of immutable bindings only gets its one shared environment now.
    let shares = plan.shares_environment();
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
                "the block cannot become a safe callable: it contains a non-local return",
            );
        }
    };
    ret(allocate_safe_callable(
        interp, heap, process, call, built, shares,
    )?)
}

/// Allocates the `SafeCallable` over a built template (§6.9.3): the compiled block, the
/// read-only `(level, index, value)` template, the validated receiver, the arity, the capture
/// names and — with `shares`, for a template of immutable bindings only — the shared environment
/// built from it now (slice WS-K91; [`build_environment`]), `nil` otherwise. `childCreate` uses the
/// same object, without `shares`, as the one-shot environment of an independent child (ADR-011
/// D.1): its entry activation is [`activate_safe_callable`]. The receiver of `call` is the block;
/// the template's oops are rooted here across the allocations.
pub(crate) fn allocate_safe_callable(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    built: capture::BuiltTemplate,
    shares: bool,
) -> Result<Oop, VmError> {
    let mark = interp.scratch.len();
    interp.scratch.push(built.receiver);
    interp.scratch.push(built.template);
    interp.scratch.push(built.names);
    let callable = (|| -> Result<Oop, VmError> {
        let environment = if shares {
            build_environment(interp, heap, process, None, mark + 1, true)?
        } else {
            Oop::NULL
        };
        interp.scratch.push(if environment.is_null() {
            interp.nil
        } else {
            environment
        });
        let class = interp.require_class(well_known_classes::SAFE_CALLABLE)?;
        interp.alloc(
            heap,
            process,
            AllocRequest::pointers(class, safe_callable_object::PLACEHOLDER_SLOT_COUNT)
                .with_tag(Tag::RUNTIME),
        )
    })();
    let roots = (interp.scratch.len() == mark + 4).then(|| {
        (
            interp.scratch[mark],
            interp.scratch[mark + 1],
            interp.scratch[mark + 2],
            interp.scratch[mark + 3],
        )
    });
    interp.scratch.truncate(mark);
    let callable = callable?;
    let (receiver, template, names, environment) =
        roots.ok_or(VmError::Layout("the safe callable's parts were not rooted"))?;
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
    rt_set_slot(heap, callable, safe_callable::ENVIRONMENT, environment)?;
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
