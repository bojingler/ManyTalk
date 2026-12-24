//! The body of [`mt_interp::TxHooks`]'s `extract` (§18.5, §§19.3–19.5; ADR-040 F.1): what the
//! completion of a handler carries out of the transactions and layers that the handler has
//! entered.
//!
//! It runs once, at the send, before anything unwinds, and relative to every scope the transfer
//! leaves. What it answers is final: no reference leads to a copy but the transfer's, so no cleanup
//! on the way sees or changes it, and nothing is left to allocate after the rollback (F.3).
//!
//! | An operand, or a component of a value | Becomes |
//! |---|---|
//! | An immediate, or an object that no abandoned scope allocated | Itself (§19.4) |
//! | A completed value that one allocated | A copy of its class and representation, each component once (§19.3) |
//! | Anything else: an identity object that one allocated, a block among them | Refused (§19.5) |
//!
//! A block that an abandoned scope made is refused until ADR-040's stage R3b rebuilds it (F.2).
//! No limit of a failure description applies: a value is carried whole or not at all, and a
//! shortage of storage is an ordinary allocation failure at the send (§27.6).

use std::collections::HashMap;

use mt_core::{AllocationClass, Branch, Format, Oop};
use mt_heap::{AllocRequest, Heap};
use mt_interp::{Abandoned, Interpreter, VmError};
use mt_process::Process;

/// The slots of a value that hold another value of the plan: `(slot, that value's position)`.
type Parts = Vec<(usize, usize)>;

/// The discarded values the operands reach, each once and after its components, with its parts.
#[derive(Default)]
struct Plan {
    values: Vec<Oop>,
    parts: Vec<Parts>,
    positions: HashMap<u64, usize>,
}

impl Plan {
    /// Adds what `operand` reaches; `false` when a discarded object there is no completed value.
    /// Without recursion, a value being as deep as the program made it. Allocates no object.
    fn add(&mut self, heap: &Heap, operand: Oop, abandoned: Abandoned) -> bool {
        // The values entered and not finished: the next slot to look at, the parts found.
        let mut open: Vec<(Oop, usize, Parts)> = Vec::new();
        let mut next = Some(operand);
        loop {
            if let Some(oop) = next.take()
                && abandoned.discards(heap, oop)
                && !self.positions.contains_key(&oop.raw())
            {
                if heap.branch(oop) != Branch::Value || !heap.is_completed(oop) {
                    return false;
                }
                open.push((oop, 0, Vec::new()));
            }
            let Some((value, slot, parts)) = open.last_mut() else {
                return true;
            };
            let slots = match heap.format(*value) {
                Format::Pointers => heap.len(*value),
                Format::Bytes | Format::Words => 0,
                _ => return false,
            };
            while next.is_none() && *slot < slots {
                let field = heap.slot(*value, *slot);
                match self.positions.get(&field.raw()) {
                    Some(&position) => parts.push((*slot, position)),
                    // Looked at again once it is in the plan.
                    None if abandoned.discards(heap, field) => {
                        next = Some(field);
                        break;
                    }
                    None => {}
                }
                *slot += 1;
            }
            if next.is_none()
                && let Some((value, _, parts)) = open.pop()
            {
                self.positions.insert(value.raw(), self.values.len());
                self.values.push(value);
                self.parts.push(parts);
            }
        }
    }
}

/// [`mt_interp::TxHooks`]'s `extract`: `operands` as they may leave the scopes `abandoned`, or
/// `false`, and nothing has happened.
pub fn extract(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    operands: &mut [Oop],
    abandoned: Abandoned,
) -> Result<bool, VmError> {
    let mut plan = Plan::default();
    if !operands
        .iter()
        .all(|&operand| plan.add(heap, operand, abandoned))
    {
        return Ok(false);
    }
    if plan.values.is_empty() {
        return Ok(true);
    }
    // The operands, the values and then their copies, rooted across the allocations.
    let mark = interp.pinned().len();
    interp.pinned().extend_from_slice(operands);
    let originals = interp.pinned().len();
    interp.pinned().extend_from_slice(&plan.values);
    let copies = interp.pinned().len();
    let copied = plan.parts.iter().enumerate().try_for_each(|(i, parts)| {
        let copy = copy_value(
            interp,
            heap,
            process,
            abandoned,
            originals + i,
            parts,
            copies,
        )?;
        interp.pinned().push(copy);
        Ok(())
    });
    if copied.is_ok() {
        for (i, operand) in operands.iter_mut().enumerate() {
            *operand = match plan.positions.get(&operand.raw()) {
                Some(&position) => interp.pinned_roots()[copies + position],
                None => interp.pinned_roots()[mark + i],
            };
        }
    }
    interp.pinned().truncate(mark);
    copied.map(|()| true)
}

/// A copy of the completed value pinned at `original` (§19.3: the exact class and representation, no
/// constructor and no accessor of the program, the completion's own checks), with the copies pinned
/// from `copies` on in the slots `parts` names. It goes to the domain that will receive it: the
/// chunks of the scope that goes on, or outside the attempt.
fn copy_value(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    abandoned: Abandoned,
    original: usize,
    parts: &[(usize, usize)],
    copies: usize,
) -> Result<Oop, VmError> {
    let value = interp.pinned_roots()[original];
    let (format, len) = (heap.format(value), heap.len(value));
    let request = AllocRequest::new(heap.class_index(value), format, len)
        .in_branch(Branch::Value)
        .in_class(AllocationClass::Application)
        .with_tag(interp.runtime_tag(process)?)
        .for_runtime();
    let copy = match abandoned.receiving {
        Some(label) => interp.alloc_in_enclosing_label(heap, process, request, label)?,
        None => interp.alloc(heap, process, request.outside_attempt())?,
    };
    // Nothing allocates below. C.11 bookkeeping: the copy outlives the scopes that hold the
    // original, and nothing else reaches it yet.
    let value = interp.pinned_roots()[original];
    match format {
        Format::Bytes => {
            let bytes = heap.bytes(value).to_vec();
            heap.set_bytes(copy, &bytes);
        }
        Format::Words => {
            for i in 0..len {
                let word = heap.word(value, i);
                heap.set_word(copy, i, word);
            }
        }
        _ => {
            for i in 0..len {
                let field = heap.slot(value, i);
                heap.set_slot(copy, i, field);
            }
            for &(slot, part) in parts {
                let part = interp.pinned_roots()[copies + part];
                heap.set_slot(copy, slot, part);
            }
        }
    }
    interp
        .complete_value(heap, copy)
        .map_err(|_| VmError::Layout("the completion of an extracted value"))?;
    Ok(copy)
}
