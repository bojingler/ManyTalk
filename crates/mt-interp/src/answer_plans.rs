//! Answer plans (§19.12.6; ADR-041 E, F): the answers a program decides before anything has failed.
//!
//! **The object.** An `AnswerPlan` is a read-only object that this module makes and nothing else does:
//! an Array of rows (`mt_core::layout::answer_plan_row`), each with the exceptions it selects, the
//! name of a restart, its arguments and how often it applies at most. Whoever uses a plan asks
//! [`rows`], which knows an imitation by its tag: a program can make an object of the class, but not
//! one that is a completed value (§28.2). Construction checks everything that does not depend on where
//! the plan goes; whether an argument may enter an execution is a question of the boundary
//! (`mt_authority::boundary`) and of the offer point.
//!
//! **The selectors** are kept as class objects and schemas, never as names and never as the
//! `ExceptionSet` they were written with: a class that is bound to another name, or a set that is
//! changed later, leaves the plan as it is.

use mt_authority::AccessFault;
use mt_core::layout::{answer_plan, answer_plan_row, class_object, well_known_classes};
use mt_core::{Oop, Tag};
use mt_heap::Heap;
use mt_process::{Marker, Process};

use crate::capture::capture_plan;
use crate::primitives::{PrimCall, PrimResult};
use crate::runtime::{rt_bytes, rt_set_slot, rt_slot};
use crate::{Interpreter, VmError};

type Out = Result<PrimResult, VmError>;

/// Why no plan was made: the text of an `InvalidArgument`, or an argument the process may not read.
enum Refusal {
    Invalid(&'static str),
    Fault(AccessFault),
}

impl From<AccessFault> for Refusal {
    fn from(fault: AccessFault) -> Refusal {
        Refusal::Fault(fault)
    }
}

/// `AnswerPlan class >> primSelecting: aKind of: aSelector choose: aName with: anArray times: bound`
/// (§19.12.6; ADR-041 F), a plan of one entry, and by arity `AnswerPlan >> primFollowedBy: aPlan`, the
/// receiver's entries before those of the argument.
///
/// `aKind` is a Symbol of `answer_plan_row::SELECTOR_KIND`, and `aSelector` an Array of exception
/// classes for `#kindOf`, a class for `#exactly` and `#tag` — whose established schema the entry then
/// records (§19.11.2) — and not looked at for `#every`. Everything is read here, into Arrays of the
/// plan's own. Anything else is `InvalidArgument`, before anything is allocated.
pub(crate) fn answer_plan_make(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let mark = interp.scratch.len();
    let read = match call.arity {
        1 => read_plans(interp, heap, process, call),
        5 => read_entry(interp, heap, process, call)?,
        _ => return Ok(PrimResult::Fail),
    };
    let made = match read {
        Ok(entries) => make(interp, heap, process, mark, entries).map(PrimResult::Return),
        Err(Refusal::Fault(fault)) => {
            Ok(crate::primitives::fault(interp, heap, process, call, fault))
        }
        Err(Refusal::Invalid(message)) => {
            let class = crate::placeholders::global_names::INVALID_ARGUMENT;
            interp.signal_from_primitive(heap, process, call, class, message)
        }
    };
    interp.scratch.truncate(mark);
    made
}

/// What [`make`] finds on the scratch holder.
enum Entries {
    /// The rows of the plan.
    Rows,
    /// One entry: its kind, its name, its bound, then the classes of a set, so many, or its one
    /// selector (`None`), then its arguments.
    One(Option<usize>),
}

fn read_plans(
    interp: &mut Interpreter,
    heap: &Heap,
    process: &Process,
    call: &PrimCall,
) -> Result<Entries, Refusal> {
    for plan in [call.receiver(process), call.arg(process, 0)] {
        let Some(rows) = rows(interp, heap, plan) else {
            return Err(Refusal::Invalid(
                "an answer plan is followed by another one",
            ));
        };
        let entries = (0..heap.len(rows)).map(|i| heap.slot(rows, i));
        interp.scratch.extend(entries);
    }
    Ok(Entries::Rows)
}

fn read_entry(
    interp: &mut Interpreter,
    heap: &Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<Result<Entries, Refusal>, VmError> {
    let [kind, selector, name, arguments, bound] = [0, 1, 2, 3, 4].map(|i| call.arg(process, i));
    let symbol = |oop| interp.is_instance_of_well_known(heap, oop, well_known_classes::SYMBOL);
    let invalid = |text| Ok(Err(Refusal::Invalid(text)));
    if !symbol(kind) {
        return invalid("an entry has a kind of selector");
    }
    if !symbol(name) {
        return invalid("the name of a restart is a Symbol");
    }
    if !interp.is_array(heap, arguments) {
        return invalid("the arguments of a restart are an Array");
    }
    if !is_bound(interp, heap, bound) {
        return invalid("an entry applies a whole number of times, and at least once");
    }
    let kind_name = rt_bytes(heap, kind)?;
    let (set, mut selected) = match kind_name {
        b"kindOf" if interp.is_array(heap, selector) => {
            let n = interp.logical_len(heap, selector);
            match crate::primitives::read_arguments(interp, heap, process, selector, n) {
                Ok(classes) => (Some(n), classes),
                Err(fault) => return Ok(Err(fault.into())),
            }
        }
        b"exactly" | b"tag" => (None, vec![selector]),
        b"every" => (None, vec![]),
        _ => return invalid("an entry selects by classes, by one class, by a tag, or everything"),
    };
    if kind_name == b"every" {
        selected.push(interp.nil);
    } else if selected.is_empty()
        || !selected
            .iter()
            .all(|&class| is_exception_class(interp, heap, class))
    {
        return invalid("an answer plan selects exception classes, or a set of them");
    }
    if kind_name == b"tag" {
        match established_schema(interp, heap, selector)? {
            Some(schema) => selected[0] = schema,
            None => return invalid("the class has no escape schema and so no tag"),
        }
    }
    let n = interp.logical_len(heap, arguments);
    let arguments = match crate::primitives::read_arguments(interp, heap, process, arguments, n) {
        Ok(arguments) => arguments,
        Err(fault) => return Ok(Err(fault.into())),
    };
    interp.scratch.extend([kind, name, bound]);
    interp.scratch.extend(selected);
    interp.scratch.extend(arguments);
    Ok(Ok(Entries::One(set)))
}

/// The plan of `entries`, which lie on the scratch holder from `mark` on. The objects are the
/// runtime's (ADR-018 C.2): in the process's own region, whatever allocation domain is selected.
fn make(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    mark: usize,
    entries: Entries,
) -> Result<Oop, VmError> {
    if let Entries::One(classes) = entries {
        let from = mark + 3;
        let to = from + classes.unwrap_or(1);
        let end = interp.scratch.len();
        let arguments = record(interp, heap, process, to..end)?;
        interp.scratch.push(arguments);
        let selector = match classes {
            Some(_) => record(interp, heap, process, from..to)?,
            None => interp.scratch[from],
        };
        let [kind, name, bound] = [0, 1, 2].map(|i| interp.scratch[mark + i]);
        let arguments = interp.scratch[end];
        interp.scratch.truncate(mark);
        // `mt_core::layout::answer_plan_row`, in the order of its elements.
        interp
            .scratch
            .extend([kind, selector, name, arguments, bound]);
        let row = record(interp, heap, process, mark..mark + answer_plan_row::LENGTH)?;
        interp.scratch.truncate(mark);
        interp.scratch.push(row);
    }
    let end = interp.scratch.len();
    let rows = record(interp, heap, process, mark..end)?;
    interp.scratch.push(rows);
    let class = well_known_classes::ANSWER_PLAN;
    let plan = interp.new_runtime_object(heap, process, class, answer_plan::SLOT_COUNT)?;
    rt_set_slot(heap, plan, answer_plan::ROWS, interp.scratch[end])?;
    heap.set_tag(plan, Tag::VALUE);
    Ok(plan)
}

/// A read-only Array of what lies on the scratch holder in `range`.
fn record(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    range: std::ops::Range<usize>,
) -> Result<Oop, VmError> {
    let record = interp.new_runtime_array(heap, process, range.len())?;
    for (i, at) in range.enumerate() {
        rt_set_slot(heap, record, i, interp.scratch[at])?;
    }
    heap.set_tag(record, Tag::VALUE);
    Ok(record)
}

/// The rows of `plan`, a read-only Array, or `None` for anything but a plan the runtime made.
pub(crate) fn rows(interp: &Interpreter, heap: &Heap, plan: Oop) -> Option<Oop> {
    (interp.is_instance_of_well_known(heap, plan, well_known_classes::ANSWER_PLAN)
        && heap.tag(plan) == Tag::VALUE)
        .then(|| heap.slot(plan, answer_plan::ROWS))
}

/// The answer plan that `plan`, the argument of an operation, brings (ADR-041 G), or `nil`.
pub(crate) fn answering(interp: &Interpreter, heap: &Heap, plan: Oop) -> Oop {
    crate::plans::facets(interp, heap, plan, [capture_plan::ANSWERING])[0]
}

/// The same for the plan a parallel operation keeps in its record: a `CapturePlan` it has accepted, or
/// `Oop::NULL`, which costs an invocation without a plan one test.
pub(crate) fn of_operation(interp: &Interpreter, heap: &Heap, plan: Oop) -> Oop {
    if plan.is_null() {
        return interp.nil;
    }
    heap.slot(plan, capture_plan::ANSWERING)
}

/// What `plan` passes with it: every argument of every entry, with the name of the restart it is for.
/// Nothing for `nil`. The oops are valid until the next allocation.
pub(crate) fn arguments(interp: &Interpreter, heap: &Heap, plan: Oop) -> Vec<(Oop, Oop)> {
    let Some(rows) = rows(interp, heap, plan) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for i in 0..heap.len(rows) {
        let row = heap.slot(rows, i);
        let restart = heap.slot(row, answer_plan_row::RESTART);
        let arguments = heap.slot(row, answer_plan_row::ARGUMENTS);
        found.extend((0..heap.len(arguments)).map(|i| (restart, heap.slot(arguments, i))));
    }
    found
}

/// What a governed child begins with: the block itself, or the callback of a parallel operation, which
/// arrives at `#callbackStarted` first (ADR-018 I).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChildEntry {
    Body,
    Callback,
}

impl Interpreter {
    /// Begins `child`, which an answer plan governs (§19.12.6; ADR-041 E): its safe callable, the plan and
    /// what the block takes lie on its stack, `nargs` with the plan. The entry is a method of the corpus,
    /// `SafeCallable >> privateGovernedBy:` and its siblings, whose activation carries the plan and the
    /// counts. For a closed child, whose attempt has begun, the base below it is an abort boundary and
    /// the search consults the plan; in any other child the default action comes first.
    pub(crate) fn activate_governed(
        &mut self,
        heap: &Heap,
        child: &mut Process,
        nargs: usize,
        entry: ChildEntry,
    ) -> Result<(), VmError> {
        let selector = match (entry, nargs) {
            (ChildEntry::Body, 1) => "privateGovernedBy:",
            (ChildEntry::Body, 2) => "privateGovernedBy:with:",
            (ChildEntry::Callback, 2) => "privateGovernedBy:callback:",
            (ChildEntry::Callback, 3) => "privateGovernedBy:callback:with:",
            (ChildEntry::Callback, 4) => "privateGovernedBy:callback:with:with:",
            _ => return Err(VmError::Layout("a governed child of no such arity")),
        };
        let callable = child.stack[child.stack.len() - nargs - 1];
        let class = self.class_of(heap, callable)?;
        let method = match self.symbol_named(heap, selector) {
            Some(selector) => self.lookup_cached(heap, class, selector)?,
            None => None,
        };
        let Some((method, _)) = method else {
            return Err(VmError::Layout(
                "an image without the entry of a governed child",
            ));
        };
        let body = child.attempt.is_none();
        crate::send::activate_method(self, heap, child, method, nargs, Marker::Governed { body })
    }
}

/// Whether `oop` is an integer of at least 1, of whatever size (§1.8.4).
fn is_bound(interp: &Interpreter, heap: &Heap, oop: Oop) -> bool {
    match oop.small_integer_value() {
        Some(n) => n >= 1,
        // Two's complement, little-endian: the last byte has the sign.
        None => {
            interp.is_instance_of_well_known(heap, oop, well_known_classes::LARGE_INTEGER)
                && rt_bytes(heap, oop).is_ok_and(|bytes| bytes.last().is_some_and(|b| *b < 0x80))
        }
    }
}

fn is_exception_class(interp: &Interpreter, heap: &Heap, class: Oop) -> bool {
    interp.is_recorded_behavior(heap, class)
        && interp.is_class_object(heap, class)
        && interp.is_exception_class(heap, class)
}

/// The escape schema that exactly `class` has established (§19.11.2), or `None`.
fn established_schema(
    interp: &Interpreter,
    heap: &Heap,
    class: Oop,
) -> Result<Option<Oop>, VmError> {
    let descriptor = rt_slot(heap, class, class_object::DESCRIPTOR)?;
    let schemas = interp.global_class(heap, "ExceptionEscapeSchema");
    let established = schemas.is_some() && heap.class_index_of(descriptor) == schemas;
    Ok(established.then_some(descriptor))
}
