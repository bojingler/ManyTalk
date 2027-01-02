//! Clean blocks described and rebuilt (`corpus/PRIMITIVES.md` "Blocks, compiled code, safe
//! callables"; ADR-T01 F row H10, TESSERA's decision T18; slice
//! tessera-hood-blocks).
//!
//! TESSERA's block request (TESSERA §1.2, edition 18 R2 and R6: a block value
//! `[9, codeIdentity, [captured inputs …]]`) needs a closure taken apart into the code it runs
//! and the values it captured, and put together again from them in another actor. A closure is
//! **clean** when nothing but those values ties it to its home activation: its code — the block's
//! own and every block nested in it — refers to no `self`, `super` or instance variable (the
//! manifest's `referencesSelf`, which the verifier checks against the bytecode), no class-side
//! variable (a `pushGlobal`, `storeGlobal` or `popStoreGlobal` whose literal is not the globals
//! table's binding of its key), no `thisContext` (`pushThisContext`), captures no `var` cell of
//! a scope outside the block (the manifest's `mutableCells`: a mutable cell cannot be shipped)
//! and makes no non-local return (`CONTAINS_NLR`, the manifest's `hasNonLocalReturn`). The
//! compiler records the first, the fourth and the fifth in the block's manifest; the second and
//! the third are recorded in the block's code itself, which [`refusal`] reads, so neither
//! compiler changes. The reasons are checked in that order and named by [`Refusal`].
//!
//! **What a clean closure holds.** Closures copy nothing (ADR-005): a block's outer accesses
//! read its defining `Context`'s slots, which `createBlock` materialised. Since the closure is
//! clean, the only outer slots it reads are the immutable bindings of its manifest (ADR-012 §4),
//! sorted by scope level and then slot index (`mt_compiler::codegen`'s capture map), and their
//! values are what [`block_clean_parts`] answers, in that order. A binding is written once,
//! before any block captures it (ADR-012 §2 rule 2), so the values are the ones the closure was
//! made over.
//!
//! **The block's index.** The blocks of a method are counted from 1 in one order: depth first,
//! each code's literal frame in literal order, a block before the blocks nested in it — the order
//! `CompiledMethod >> disassembly` lists them and `CompiledMethod >> blocks` answers them. A
//! literal block of an inlined form (`ifTrue:`, since main's slice WS-K90 `ifNil:` and its kin, a
//! binding block, a loop body) is no block: it compiled to control flow. The compiler never shares
//! a block literal between two slots (`mt_compiler::codegen`'s `literal_index`), so every block has
//! one index.
//!
//! **Rebuilding.** [`method_clean_block_at_copying`] makes a closure of a clean block over a
//! fresh environment holding the given values: one synthetic `Context` per scope level the
//! manifest names, chained through `OUTER`, `HOME` `nil`, as a safe callable's activation builds
//! its environment (`primitives::blocks::activate_safe_callable`), each value at its binding's
//! slot; the closure's `RECEIVER` is `nil`, which no instruction of a clean block reads. The
//! closure is the calling process's object, made where `createBlock` makes one (ADR-018 C.2).

use mt_bytecode::Instruction;
use mt_bytecode::layout::{block, method};
use mt_core::Oop;
use mt_core::Tag;
use mt_core::layout::{
    block_closure, capture_manifest_object as cm, environment, global_binding, globals_table,
    special_objects, well_known_classes,
};
use mt_heap::{AllocRequest, Heap};
use mt_process::Process;

use super::{PrimCall, PrimResult, fault, read_arguments};
use crate::capture::{captured_value, manifest_entries};
use crate::runtime::{rt_bytes, rt_int, rt_set_slot, rt_slot, small, special};
use crate::{Interpreter, VmError};

type Out = Result<PrimResult, VmError>;

/// Why a block is not clean, in the order [`refusal`] checks: the Symbol the corpus's
/// `cleanRefusal` answers and `CleanBlockError >> reason` carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The block or a nested block refers to `self`, `super` or an instance variable.
    Receiver,
    /// The block or a nested block refers to a class-side variable (a class variable).
    ClassVariable,
    /// The block or a nested block refers to `thisContext`.
    ThisContext,
    /// The block or a nested block captures a `var` cell of a scope outside the block.
    MutableCell,
    /// The block or a nested block makes a non-local return (`^`).
    NonLocalReturn,
}

impl Refusal {
    /// The reason's Symbol (without `#`).
    pub fn symbol(self) -> &'static str {
        match self {
            Refusal::Receiver => "receiver",
            Refusal::ClassVariable => "classVariable",
            Refusal::ThisContext => "thisContext",
            Refusal::MutableCell => "mutableCell",
            Refusal::NonLocalReturn => "nonLocalReturn",
        }
    }
}

fn is_nil(interp: &Interpreter, oop: Oop) -> bool {
    oop.is_null() || oop == interp.nil
}

/// Whether `oop` is a `CompiledMethod` the runtime made (slice WS-K34's rule for compiled code).
fn is_runtime_method(interp: &Interpreter, heap: &Heap, oop: Oop) -> bool {
    interp.is_instance_of_well_known(heap, oop, well_known_classes::COMPILED_METHOD)
        && interp.is_runtime_code(heap, oop)
}

/// Whether `binding`, the literal a global instruction names, is the globals table's binding of
/// its key: a global (`Smalltalk at:`), not a class variable, whose binding object lives in its
/// declaring class's `CLASS_VARIABLES` instead. Keys are interned Symbols, compared by identity.
fn is_global_binding(interp: &Interpreter, heap: &Heap, binding: Oop) -> Result<bool, VmError> {
    if !binding.is_reference()
        || !heap.format(binding).holds_oops()
        || heap.len(binding) < global_binding::SLOT_COUNT
    {
        return Ok(false);
    }
    let globals = special(heap, interp, special_objects::GLOBALS)?;
    if is_nil(interp, globals) {
        return Ok(false);
    }
    let key = rt_slot(heap, binding, global_binding::KEY)?;
    let keys = rt_slot(heap, globals, globals_table::KEYS)?;
    let bindings = rt_slot(heap, globals, globals_table::BINDINGS)?;
    let size = rt_int(heap, globals, globals_table::SIZE)? as usize;
    for i in 0..size.min(heap.len(keys)) {
        if rt_slot(heap, keys, i)? == key {
            return Ok(rt_slot(heap, bindings, i)? == binding);
        }
    }
    Ok(false)
}

/// What the code of a block and of every block nested in it refers to, of what its manifest
/// does not record: `thisContext`, and a class variable.
#[derive(Default)]
struct CodeUses {
    this_context: bool,
    class_variable: bool,
}

fn scan_code(
    interp: &Interpreter,
    heap: &Heap,
    code: Oop,
    uses: &mut CodeUses,
) -> Result<(), VmError> {
    // The blocks still to read, not the native stack: a source may nest them as deep as it likes.
    let mut waiting = vec![code];
    while let Some(code) = waiting.pop() {
        let bytecodes = rt_slot(heap, code, block::BYTECODES)?;
        let instructions = Instruction::decode_all(rt_bytes(heap, bytecodes)?)
            .map_err(|_| VmError::Layout("a block's bytecodes do not decode"))?;
        for (_, instruction) in instructions {
            match instruction {
                Instruction::PushThisContext => uses.this_context = true,
                Instruction::PushGlobal(i)
                | Instruction::StoreGlobal(i)
                | Instruction::PopStoreGlobal(i) => {
                    let literal = rt_slot(heap, code, block::LITERALS_START + usize::from(i))?;
                    if !is_global_binding(interp, heap, literal)? {
                        uses.class_variable = true;
                    }
                }
                _ => {}
            }
        }
        for slot in block::LITERALS_START..heap.len(code) {
            let literal = rt_slot(heap, code, slot)?;
            if interp.is_runtime_block(heap, literal) {
                waiting.push(literal);
            }
        }
    }
    Ok(())
}

/// Why the runtime-made `CompiledBlock` `cb` is not clean, or `None` when it is (the module
/// documentation): the first of [`Refusal`]'s reasons that holds.
pub(crate) fn refusal(
    interp: &Interpreter,
    heap: &Heap,
    cb: Oop,
) -> Result<Option<Refusal>, VmError> {
    let manifest = rt_slot(heap, cb, block::MANIFEST)?;
    let manifest = if is_nil(interp, manifest) {
        None
    } else if !heap.format(manifest).holds_oops() || heap.len(manifest) < cm::SLOT_COUNT {
        return Err(VmError::Layout("CaptureManifest slots"));
    } else {
        Some(manifest)
    };
    let flag = |manifest: Option<Oop>, slot: usize| -> Result<bool, VmError> {
        match manifest {
            Some(m) => Ok(rt_slot(heap, m, slot)? == interp.true_object),
            None => Ok(false),
        }
    };
    if flag(manifest, cm::REFERENCES_SELF)? {
        return Ok(Some(Refusal::Receiver));
    }
    let mut uses = CodeUses::default();
    scan_code(interp, heap, cb, &mut uses)?;
    if uses.class_variable {
        return Ok(Some(Refusal::ClassVariable));
    }
    if uses.this_context {
        return Ok(Some(Refusal::ThisContext));
    }
    if let Some(m) = manifest {
        let cells = rt_slot(heap, m, cm::MUTABLE_CELLS)?;
        if !is_nil(interp, cells) && heap.len(cells) > 0 {
            return Ok(Some(Refusal::MutableCell));
        }
    }
    if rt_slot(heap, cb, block::CONTAINS_NLR)? == interp.true_object
        || flag(manifest, cm::HAS_NON_LOCAL_RETURN)?
    {
        return Ok(Some(Refusal::NonLocalReturn));
    }
    Ok(None)
}

fn collect_blocks(
    interp: &Interpreter,
    heap: &Heap,
    code: Oop,
    out: &mut Vec<Oop>,
) -> Result<(), VmError> {
    // Each code with the literal to go on at, not the native stack (see `scan_code`).
    let mut open = vec![(code, method::LITERALS_START)];
    while let Some((code, from)) = open.pop() {
        for slot in from..heap.len(code) {
            let literal = rt_slot(heap, code, slot)?;
            if interp.is_runtime_block(heap, literal) {
                out.push(literal);
                open.push((code, slot + 1));
                open.push((literal, method::LITERALS_START));
                break;
            }
        }
    }
    Ok(())
}

/// The blocks of the runtime-made `CompiledMethod` `method` in the order of their indices (the
/// module documentation): depth first, each code's literal frame in literal order, a block
/// before the blocks nested in it. The oops are not rooted: read before any allocation.
pub(crate) fn blocks_of(
    interp: &Interpreter,
    heap: &Heap,
    method: Oop,
) -> Result<Vec<Oop>, VmError> {
    let mut out = Vec::new();
    collect_blocks(interp, heap, method, &mut out)?;
    Ok(out)
}

/// The `(scope level, slot index)` of `cb`'s immutable bindings, in manifest order: the order of
/// a clean closure's captured values.
fn binding_slots(interp: &Interpreter, heap: &Heap, cb: Oop) -> Result<Vec<(u16, u16)>, VmError> {
    let manifest = rt_slot(heap, cb, block::MANIFEST)?;
    if is_nil(interp, manifest) {
        return Ok(Vec::new());
    }
    let entries = rt_slot(heap, manifest, cm::IMMUTABLE_BINDINGS)?;
    Ok(manifest_entries(interp, heap, entries)?
        .into_iter()
        .map(|(_, level, index)| (level, index))
        .collect())
}

/// `BlockClosure >> cleanRefusal`, `CompiledBlock >> cleanRefusal` (`blockCleanRefusal`): `nil`
/// for a clean block (the module documentation), otherwise the Symbol of the first reason that
/// holds — `#receiver`, `#classVariable`, `#thisContext`, `#mutableCell`, `#nonLocalReturn` —,
/// and `#notARuntimeBlock` for a closure over a block or a context the runtime did not make
/// (slice WS-K34). A closure is as clean as its block. Fails for any other receiver.
pub fn block_clean_refusal(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let receiver = call.receiver(process);
    let cb = if interp.is_closure(heap, receiver) {
        if !interp.is_runtime_closure(heap, receiver) {
            return Ok(PrimResult::Return(interp.intern(
                heap,
                process,
                b"notARuntimeBlock",
            )?));
        }
        rt_slot(heap, receiver, block_closure::COMPILED_BLOCK)?
    } else if interp.is_runtime_block(heap, receiver) {
        receiver
    } else {
        return Ok(PrimResult::Fail);
    };
    match refusal(interp, heap, cb)? {
        None => Ok(PrimResult::Return(interp.nil)),
        Some(reason) => Ok(PrimResult::Return(interp.intern(
            heap,
            process,
            reason.symbol().as_bytes(),
        )?)),
    }
}

/// `BlockClosure >> cleanParts` (`blockCleanParts`): for a clean closure the runtime made, a
/// fresh read-only `Array` `{ homeMethod. blockIndex. copiedValues }` — the `CompiledMethod` the
/// block belongs to, the block's index among that method's blocks ([`blocks_of`]) and a fresh
/// read-only `Array` of the values the closure captured, in the order of its manifest's
/// immutable bindings. Both Arrays are made as `Array >> asReadOnlyCopy` makes one (the home
/// region, then tag 1), so they launder nothing: the boundary engine judges each element
/// wherever they cross. Whether the values may cross is the caller's affair. Fails into the body
/// for anything else; the values are read, not written, and the answer is fresh, as
/// `methodLiterals`' is (an immutable read).
pub fn block_clean_parts(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let closure = call.receiver(process);
    if !interp.is_closure(heap, closure) || !interp.is_runtime_closure(heap, closure) {
        return Ok(PrimResult::Fail);
    }
    let cb = rt_slot(heap, closure, block_closure::COMPILED_BLOCK)?;
    if refusal(interp, heap, cb)?.is_some() {
        return Ok(PrimResult::Fail);
    }
    let home = rt_slot(heap, cb, block::HOME_METHOD)?;
    if !is_runtime_method(interp, heap, home) {
        return Ok(PrimResult::Fail);
    }
    let Some(position) = blocks_of(interp, heap, home)?.iter().position(|&b| b == cb) else {
        return Ok(PrimResult::Fail);
    };
    let slots = binding_slots(interp, heap, cb)?;
    let outer = rt_slot(heap, closure, block_closure::OUTER_CONTEXT)?;
    if !slots.is_empty() && is_nil(interp, outer) {
        return Ok(PrimResult::Fail);
    }
    let mark = interp.scratch.len();
    let values = interp.new_runtime_array(heap, process, slots.len())?;
    interp.scratch.push(values);
    let parts = match interp.new_runtime_array(heap, process, 3) {
        Ok(parts) => parts,
        Err(e) => {
            interp.scratch.truncate(mark);
            return Err(e);
        }
    };
    let values = interp.scratch[mark];
    interp.scratch.truncate(mark);
    // Nothing allocates below: the closure, its block and its home are re-read from the frame.
    let closure = call.receiver(process);
    let cb = rt_slot(heap, closure, block_closure::COMPILED_BLOCK)?;
    let home = rt_slot(heap, cb, block::HOME_METHOD)?;
    for (k, &(level, index)) in slots.iter().enumerate() {
        let value = captured_value(interp, heap, closure, level, index)?;
        rt_set_slot(heap, values, k, value)?;
    }
    rt_set_slot(heap, parts, 0, home)?;
    rt_set_slot(heap, parts, 1, small(position as i64 + 1))?;
    rt_set_slot(heap, parts, 2, values)?;
    heap.set_tag(values, Tag::VALUE);
    heap.set_tag(parts, Tag::VALUE);
    Ok(PrimResult::Return(parts))
}

/// `CompiledMethod >> cleanBlockAt: blockIndex copying: anArray`
/// (`methodCleanBlockAtCopying`): a new closure of the receiver's clean block at `blockIndex`
/// ([`blocks_of`]) over a fresh environment holding `anArray`'s elements as its immutable
/// bindings, in manifest order (the module documentation): one synthetic `Context` per scope
/// level, runtime-protected, chained through `OUTER`, `HOME` `nil` — no activation to return to,
/// and a clean block makes no non-local return —, the closure's `RECEIVER` `nil`. The elements
/// are read through the barrier with the caller's authority (`OwnershipError` before any
/// effect). Fails into the body for a receiver that is no runtime-made `CompiledMethod`, an index
/// that names no clean block, `anArray` not an `Array` or not of the block's count of values.
pub fn method_clean_block_at_copying(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let method = call.receiver(process);
    if !is_runtime_method(interp, heap, method) {
        return Ok(PrimResult::Fail);
    }
    let Some(index) = call.arg(process, 0).small_integer_value() else {
        return Ok(PrimResult::Fail);
    };
    let blocks = blocks_of(interp, heap, method)?;
    if index < 1 || index as usize > blocks.len() {
        return Ok(PrimResult::Fail);
    }
    let cb = blocks[index as usize - 1];
    if refusal(interp, heap, cb)?.is_some() {
        return Ok(PrimResult::Fail);
    }
    let array = call.arg(process, 1);
    if !interp.is_array(heap, array) {
        return Ok(PrimResult::Fail);
    }
    let slots = binding_slots(interp, heap, cb)?;
    // The Array's logical size, as every program's Array is read (D205; RV-PF6's finding 3).
    if interp.logical_len(heap, array) != slots.len() {
        return Ok(PrimResult::Fail);
    }
    let values = match read_arguments(interp, heap, process, array, slots.len()) {
        Ok(values) => values,
        Err(f) => return Ok(fault(interp, heap, process, call, f)),
    };
    let mut levels = 0usize;
    let mut width: Vec<usize> = Vec::new();
    for &(level, index) in &slots {
        let (level, index) = (usize::from(level), usize::from(index));
        if level == 0 {
            return Err(VmError::Layout("a manifest entry at scope level 0"));
        }
        levels = levels.max(level);
        if width.len() < level {
            width.resize(level, 0);
        }
        width[level - 1] = width[level - 1].max(index + 1);
    }
    // Rooted across the allocations (each a collection point): the block, the values, then the
    // contexts as they are made, outermost first so that each can point at the one outside it.
    let mark = interp.scratch.len();
    interp.scratch.push(cb);
    interp.scratch.extend(values);
    let contexts = interp.scratch.len();
    let made = (|| -> Result<Oop, VmError> {
        let context_class = interp.require_class(well_known_classes::VARIABLE_ENVIRONMENT)?;
        for level in (0..levels).rev() {
            let request =
                AllocRequest::pointers(context_class, environment::NAMED_SLOTS + width[level])
                    .with_tag(Tag::RUNTIME);
            let ctx = interp.alloc(heap, process, request)?;
            rt_set_slot(heap, ctx, environment::PROCESS, process.object)?;
            if interp.scratch.len() > contexts {
                let outer = interp.scratch[interp.scratch.len() - 1];
                rt_set_slot(heap, ctx, environment::OUTER, outer)?;
            }
            rt_set_slot(heap, ctx, environment::FRAME_ID, small(-1))?;
            rt_set_slot(heap, ctx, environment::GENERATION, small(0))?;
            interp.scratch.push(ctx);
        }
        // A closure is an object the runtime creates for the execution itself (ADR-018 C.2), as
        // `createBlock` makes one: in the process's home region whatever domain is selected.
        let closure_class = interp.require_class(well_known_classes::BLOCK_CLOSURE)?;
        let tag = interp.runtime_tag(process)?;
        interp.alloc(
            heap,
            process,
            AllocRequest::pointers(closure_class, block_closure::SLOT_COUNT)
                .with_tag(tag)
                .for_runtime(),
        )
    })();
    let closure = match made {
        Ok(closure) => closure,
        Err(e) => {
            interp.scratch.truncate(mark);
            return Err(e);
        }
    };
    // Nothing allocates below: the oops read from the scratch holder stay current. The context
    // of scope level `l` is `scratch[contexts + levels - l]`.
    for (k, &(level, index)) in slots.iter().enumerate() {
        let value = interp.scratch[mark + 1 + k];
        let ctx = interp.scratch[contexts + levels - usize::from(level)];
        rt_set_slot(
            heap,
            ctx,
            environment::NAMED_SLOTS + usize::from(index),
            value,
        )?;
    }
    let outer = if levels == 0 {
        interp.nil
    } else {
        interp.scratch[contexts + levels - 1]
    };
    let cb = interp.scratch[mark];
    interp.scratch.truncate(mark);
    rt_set_slot(heap, closure, block_closure::COMPILED_BLOCK, cb)?;
    rt_set_slot(heap, closure, block_closure::OUTER_CONTEXT, outer)?;
    rt_set_slot(heap, closure, block_closure::RECEIVER, interp.nil)?;
    Ok(PrimResult::Return(closure))
}
