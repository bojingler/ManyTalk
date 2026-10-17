//! Blocks, compiled code and safe callables (`corpus/PRIMITIVES.md` "Blocks, compiled code,
//! safe callables").

use mt_bytecode::layout::{block, method};
use mt_core::layout::{
    IMAGE_SHARED_TAG, block_closure, context, safe_callable, well_known_classes,
};
use mt_core::{Oop, Tag};
use mt_heap::{AllocRequest, Heap};
use mt_process::{Frame, FrameKind, Process};

use super::{PrimCall, PrimResult};
use crate::placeholders::{
    association_object, global_names, pragma_object, primitive_declaration, safe_callable_template,
};
use crate::placeholders::{capture_manifest_object as cm, manifest_entry, safe_callable_object};
use crate::runtime::{rt_int, rt_set_slot, rt_slot, small};
use crate::{Interpreter, VmError};

type Out = Result<PrimResult, VmError>;

fn ret(v: Oop) -> Out {
    Ok(PrimResult::Return(v))
}

fn is_block(interp: &Interpreter, heap: &Heap, oop: Oop) -> bool {
    interp.is_instance_of_well_known(heap, oop, well_known_classes::BLOCK_CLOSURE)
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
        Ok(()) => Ok(PrimResult::Pushed),
        Err(VmError::WrongArity { .. }) => Ok(PrimResult::Fail),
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
    process.stack.truncate(call.base);
    for i in 0..n {
        let v = rt_slot(heap, array, i)?;
        process.stack.push(v);
    }
    interp.activate_block(heap, process, closure, n)?;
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
    ret(rt_slot(heap, closure, block_closure::COMPILED_BLOCK)?)
}

fn compiled_block_slot(
    interp: &Interpreter,
    heap: &Heap,
    call: &PrimCall,
    process: &Process,
    slot: usize,
) -> Out {
    let cb = call.receiver(process);
    if !interp.is_instance_of_well_known(heap, cb, well_known_classes::COMPILED_BLOCK) {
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
    if !interp.is_instance_of_well_known(heap, m, well_known_classes::COMPILED_METHOD) {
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
    if !interp.is_instance_of_well_known(heap, m, well_known_classes::COMPILED_METHOD) {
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
    if !interp.is_instance_of_well_known(heap, m, well_known_classes::COMPILED_METHOD) {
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
    let result = interp.new_array(heap, process, count)?;
    let mark = interp.scratch.len();
    interp.scratch.push(result);
    for i in 0..count {
        let tag = interp.alloc_tag(process);
        let pair = interp.alloc_instance(heap, process, association, 0, tag)?;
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
        rt_set_slot(heap, result, i, pair)?;
    }
    let result = interp.scratch[mark];
    interp.scratch.truncate(mark);
    ret(result)
}

fn is_safe_callable(interp: &Interpreter, heap: &Heap, oop: Oop) -> bool {
    interp.is_instance_of_well_known(heap, oop, well_known_classes::SAFE_CALLABLE)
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
    process.stack.truncate(call.base);
    for i in 0..n {
        let v = rt_slot(heap, array, i)?;
        process.stack.push(v);
    }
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
/// pushes the block activation over the callable and its `nargs` arguments.
pub(crate) fn activate_safe_callable(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    nargs: usize,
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
        let ctx = interp.alloc(
            heap,
            process,
            AllocRequest::pointers(class, context::NAMED_SLOTS + width[level])
                .with_tag(Tag::RUNTIME),
        )?;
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
    process.push_frame(frame);
    Ok(())
}

/// Whether `oop` may be captured by a safe callable (§6.9.3): an immediate, a completed value or
/// read-only identity object (tag 1), or shared-region storage, whose access is ordinary shared
/// managed-memory access (§6.9.8). Process-owned mutable storage, runtime-protected objects
/// (contexts, closures, leases, capabilities) are rejected.
fn admissible(heap: &Heap, oop: Oop) -> bool {
    !oop.is_reference() || matches!(heap.tag(oop), t if t == Tag::VALUE || t.0 == IMAGE_SHARED_TAG)
}

/// `(name, level, index)` of the entries in a manifest Array (or none for `nil`).
pub(crate) fn manifest_entries(
    interp: &Interpreter,
    heap: &Heap,
    entries: Oop,
) -> Result<Vec<(Oop, u16, u16)>, VmError> {
    if entries.is_null() || entries == interp.nil {
        return Ok(Vec::new());
    }
    (0..heap.len(entries))
        .map(|i| {
            let e = rt_slot(heap, entries, i)?;
            let name = rt_slot(heap, e, manifest_entry::PLACEHOLDER_NAME)?;
            let level = rt_int(heap, e, manifest_entry::PLACEHOLDER_LEVEL)?;
            let index = rt_int(heap, e, manifest_entry::PLACEHOLDER_INDEX)?;
            Ok((name, level as u16, index as u16))
        })
        .collect()
}

/// The current contents of the outer binding `level`/`index` of `closure`.
pub(crate) fn captured_value(
    interp: &Interpreter,
    heap: &Heap,
    closure: Oop,
    level: u16,
    index: u16,
) -> Result<Oop, VmError> {
    let mut ctx = rt_slot(heap, closure, block_closure::OUTER_CONTEXT)?;
    for _ in 1..level {
        if ctx.is_null() || ctx == interp.nil {
            return Err(VmError::Layout("captured binding beyond the context chain"));
        }
        ctx = rt_slot(heap, ctx, context::OUTER)?;
    }
    if ctx.is_null() || ctx == interp.nil {
        return Err(VmError::Layout("captured binding without a context"));
    }
    rt_slot(heap, ctx, context::NAMED_SLOTS + index as usize)
}

/// `BlockClosure >> asSafeCallableSnapshotting:` (§6.9.3, §6.9.6, §6.9.9): validates the
/// block's manifest against the snapshot plan, rejects lexical non-local returns and
/// inadmissible captures, and builds the immutable template (flat `(level, index, value)`
/// triples) and the `SafeCallable`. Any rejection fails into `InvalidCapture`.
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
    let cb = rt_slot(heap, closure, block_closure::COMPILED_BLOCK)?;
    if rt_slot(heap, cb, block::CONTAINS_NLR)? == interp.true_object {
        return Ok(PrimResult::Fail);
    }
    let manifest = rt_slot(heap, cb, block::MANIFEST)?;
    let (immutable, mutable, references_self) = if manifest.is_null() || manifest == interp.nil {
        (Vec::new(), Vec::new(), false)
    } else {
        if heap.len(manifest) <= cm::PLACEHOLDER_HAS_NON_LOCAL_RETURN {
            return Err(VmError::Layout("CaptureManifest slots"));
        }
        if rt_slot(heap, manifest, cm::PLACEHOLDER_HAS_NON_LOCAL_RETURN)? == interp.true_object {
            return Ok(PrimResult::Fail);
        }
        (
            manifest_entries(
                interp,
                heap,
                rt_slot(heap, manifest, cm::PLACEHOLDER_IMMUTABLE_BINDINGS)?,
            )?,
            manifest_entries(
                interp,
                heap,
                rt_slot(heap, manifest, cm::PLACEHOLDER_MUTABLE_CELLS)?,
            )?,
            rt_slot(heap, manifest, cm::PLACEHOLDER_REFERENCES_SELF)? == interp.true_object,
        )
    };
    let plan_names: Vec<Oop> = if plan.is_null() || plan == interp.nil {
        Vec::new()
    } else if interp.is_instance_of_well_known(heap, plan, well_known_classes::ARRAY) {
        (0..heap.len(plan))
            .map(|i| rt_slot(heap, plan, i))
            .collect::<Result<_, _>>()?
    } else {
        return Ok(PrimResult::Fail);
    };
    // Every mutable cell needs a snapshot policy; every plan entry must name a binding.
    if mutable.iter().any(|(name, ..)| !plan_names.contains(name))
        || plan_names
            .iter()
            .any(|p| !mutable.iter().chain(immutable.iter()).any(|(n, ..)| n == p))
    {
        return Ok(PrimResult::Fail);
    }
    let receiver = if references_self {
        let r = rt_slot(heap, closure, block_closure::RECEIVER)?;
        if !admissible(heap, r) {
            return Ok(PrimResult::Fail);
        }
        r
    } else {
        interp.nil
    };
    let entries: Vec<(Oop, u16, u16)> = immutable.into_iter().chain(mutable).collect();
    for &(_, level, index) in &entries {
        if !admissible(heap, captured_value(interp, heap, closure, level, index)?) {
            return Ok(PrimResult::Fail);
        }
    }
    let mark = interp.scratch.len();
    interp.scratch.push(receiver);
    let template = interp.new_array(
        heap,
        process,
        entries.len() * safe_callable_template::PLACEHOLDER_STRIDE,
    )?;
    interp.scratch.push(template);
    let names = interp.new_array(heap, process, entries.len())?;
    interp.scratch.push(names);
    let closure = call.receiver(process);
    for (k, &(_, level, index)) in entries.iter().enumerate() {
        let value = captured_value(interp, heap, closure, level, index)?;
        let (template, names) = (interp.scratch[mark + 1], interp.scratch[mark + 2]);
        let base = k * safe_callable_template::PLACEHOLDER_STRIDE;
        rt_set_slot(heap, template, base, small(i64::from(level)))?;
        rt_set_slot(heap, template, base + 1, small(i64::from(index)))?;
        rt_set_slot(heap, template, base + 2, value)?;
        // Names are re-read from the manifest objects, which the collector may have moved.
        let cb = rt_slot(heap, closure, block_closure::COMPILED_BLOCK)?;
        let manifest = rt_slot(heap, cb, block::MANIFEST)?;
        let name = if manifest.is_null() || manifest == interp.nil {
            interp.nil
        } else {
            let imm = manifest_entries(
                interp,
                heap,
                rt_slot(heap, manifest, cm::PLACEHOLDER_IMMUTABLE_BINDINGS)?,
            )?;
            let mut_ = manifest_entries(
                interp,
                heap,
                rt_slot(heap, manifest, cm::PLACEHOLDER_MUTABLE_CELLS)?,
            )?;
            imm.into_iter()
                .chain(mut_)
                .nth(k)
                .map_or(interp.nil, |(n, ..)| n)
        };
        rt_set_slot(heap, names, k, name)?;
    }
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
    // The template and its names are immutable (§6.9.4): read-only identity arrays.
    heap.set_tag(template, Tag::VALUE);
    heap.set_tag(names, Tag::VALUE);
    ret(callable)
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
