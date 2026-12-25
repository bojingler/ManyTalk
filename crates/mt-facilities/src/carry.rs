//! The values a failure description carries (§1.4 "Shared components", §19.3, §19.8; ADR-016 §3,
//! ADR-019 L.3): counted under the export's limits, and copied out of an aborted attempt.
//!
//! [`Encoder::carry`] is the one way for a value into a description. It adds the value to the
//! representations the description holds so far ([`mt_values::Representations`], where the counting
//! is described): each distinct representation counts once in the whole payload, whether its
//! occurrences share it or were built separately, and a value beyond a limit is refused as a whole
//! ([`Excess`]), a number above all, which is never shortened. The occurrences of one
//! representation become one value in the description, which no program can tell (§1.1, §1.2).
//!
//! At a transaction's abort boundary the representations the value added are then copied out of the
//! attempt's chunks, a component before its container, so that each is copied once and the copy
//! shares its components where the original did (§1.4: "a copy has a stored size no greater than
//! that of the value from which it was made"). Neither the walk nor the copying recurs with the
//! nesting.

use mt_core::layout::well_known_classes as w;
use mt_core::{AllocationClass, AttemptId, Branch, Format, Oop};
use mt_heap::{AllocRequest, Heap};
use mt_interp::{Interpreter, VmError};
use mt_process::Process;
use mt_values::Refusal;

use crate::failure::{Attempt, Encoder, Exhausted, reporting, reporting_check};
use crate::support::{Pins, is_well_known};

/// `?` for an [`Attempt`]: returns `Ok(Err(Exhausted))` or `Err` from the enclosing function.
macro_rules! attempt {
    ($e:expr) => {
        match $e {
            Ok(Ok(v)) => v,
            Ok(Err(exhausted)) => return Ok(Err(exhausted)),
            Err(e) => return Err(e),
        }
    };
}
pub(crate) use attempt;

/// The limit a value would exceed ([`Encoder::carry`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Excess {
    /// `payload_nodes`, or a projection's `#nodes`.
    Nodes,
    /// `payload_bytes`, or a projection's `#bytes`.
    Bytes,
}

impl Excess {
    /// The truncation reason of a `ProjectedDescription`.
    pub(crate) fn reason(self) -> &'static str {
        match self {
            Excess::Nodes => "nodes",
            Excess::Bytes => "bytes",
        }
    }
}

impl Encoder<'_> {
    /// `value` as the description holds it: a completed value counted and, at an abort boundary,
    /// copied out of the aborted attempt's chunks where it lies in them; any other reference
    /// itself, which its callers have found admissible (§19.4: it keeps its identity). The
    /// [`Excess`] of a value too large leaves nothing behind and has allocated nothing in the heap.
    pub(crate) fn carry(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        value: Oop,
    ) -> Attempt<Result<Oop, Excess>> {
        let added = match interp.exported_mut().carried.add(heap, value) {
            Ok(Some(added)) => added,
            Ok(None) => return Ok(Ok(Ok(value))),
            Err(Refusal::Nodes) => return Ok(Ok(Err(Excess::Nodes))),
            Err(Refusal::Bytes) => return Ok(Ok(Err(Excess::Bytes))),
            Err(Refusal::Exhausted) => return Ok(Err(Exhausted)),
        };
        if let Some(attempt) = self.aborted() {
            for record in added.first_new..interp.exported().carried.len() {
                attempt!(self.copy_out(interp, heap, process, record, attempt));
            }
        }
        Ok(Ok(Ok(interp.exported().carried.value(added.root))))
    }

    /// Puts a copy outside the chunks of `attempt` in the place of the value of `record`, where it
    /// lies in them; the records of its components come before it. The copy is of the exact class
    /// and representation (§19.3), made without a constructor of the application (F-34.3-057) and
    /// completed through the value semantics, which computes the semantic hash and the
    /// reference-free mark again (ADR-016 §2). A Symbol is unique by its characters, so the
    /// interned one takes its place.
    fn copy_out(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        record: usize,
        attempt: AttemptId,
    ) -> Attempt<()> {
        let value = interp.exported().carried.value(record);
        if !value.is_reference() || heap.attempt_of(value) != Some(attempt) {
            return Ok(Ok(()));
        }
        let copy = if is_well_known(interp, heap, value, w::SYMBOL) {
            let name = heap.bytes(value).to_vec();
            attempt!(reporting(interp.intern(heap, process, &name)))
        } else if heap.format(value).holds_oops() {
            attempt!(self.copy_fields(interp, heap, process, record, attempt))
        } else {
            attempt!(self.copy_elements(interp, heap, process, value))
        };
        interp.exported_mut().carried.replace(record, copy);
        Ok(Ok(()))
    }

    /// A copy of the value of `record`, which has pointer fields: its components as the
    /// description holds them. The numerator, the denominator and the scale of a number have no
    /// records (§1.4: they are its elements), so they are copied here.
    fn copy_fields(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        record: usize,
        attempt: AttemptId,
    ) -> Attempt<Oop> {
        let len = heap.len(interp.exported().carried.value(record));
        let has_records = interp.exported().carried.field_count(record) == len;
        let pins = Pins::open(interp);
        let copied = (|| -> Attempt<Oop> {
            // Empty where the components have records.
            let mut elements = Vec::new();
            for index in 0..if has_records { 0 } else { len } {
                let mut element = heap.slot(interp.exported().carried.value(record), index);
                if element.is_reference() && heap.attempt_of(element) == Some(attempt) {
                    element = attempt!(self.copy_elements(interp, heap, process, element));
                }
                elements.push(pins.hold(interp, element));
            }
            let value = interp.exported().carried.value(record);
            let copy = attempt!(self.fresh_like(interp, heap, process, value));
            let placement = self.placement();
            for index in 0..len {
                let field = match elements.get(index) {
                    Some(&element) => pins.get(interp, element),
                    None => interp.exported().carried.field(heap, record, index),
                };
                // C.11 bookkeeping: a fresh copy outside the attempt's chunks (C.6, L.3), which
                // the rollback leaves whole and which nothing else reaches yet.
                placement.fill(heap, copy, index, field)?;
            }
            completed(interp, heap, copy)
        })();
        pins.release(interp);
        copied
    }

    /// A copy of the byte or word value `value`, its elements copied.
    fn copy_elements(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        value: Oop,
    ) -> Attempt<Oop> {
        // C.11 bookkeeping, as in `copy_fields`: the reads are of a completed value the attempt
        // allocated (immutable, its own), the fills of a fresh copy outside its chunks.
        let copy = match heap.format(value) {
            Format::Bytes => {
                let bytes = heap.bytes(value).to_vec();
                let copy = attempt!(self.fresh_like(interp, heap, process, value));
                heap.set_bytes(copy, &bytes);
                copy
            }
            Format::Words => {
                let words: Vec<u64> = (0..heap.len(value)).map(|i| heap.word(value, i)).collect();
                let copy = attempt!(self.fresh_like(interp, heap, process, value));
                for (index, word) in words.into_iter().enumerate() {
                    heap.set_word(copy, index, word);
                }
                copy
            }
            _ => return Err(VmError::Layout("a value without elements to copy")),
        };
        completed(interp, heap, copy)
    }

    /// Construction storage of the class, format and length of `value` (Reporting, after the fault
    /// hook, where the export's allocations go). A GC point.
    fn fresh_like(
        &self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        value: Oop,
    ) -> Attempt<Oop> {
        if let Err(exhausted) = reporting_check() {
            return Ok(Err(exhausted));
        }
        let shape = AllocRequest::new(heap.class_index(value), heap.format(value), heap.len(value))
            .in_branch(Branch::Value)
            .in_class(AllocationClass::Reporting);
        let request = attempt!(reporting(self.placement().request(interp, process, shape)));
        reporting(interp.alloc(heap, process, request))
    }
}

/// `copy` completed. It holds what a completed value of its class holds, so its completion refuses
/// nothing.
fn completed(interp: &Interpreter, heap: &mut Heap, copy: Oop) -> Attempt<Oop> {
    match interp.complete_value(heap, copy) {
        Ok(()) => Ok(Ok(copy)),
        Err(_) => Err(VmError::Layout("completion of a copied value")),
    }
}
