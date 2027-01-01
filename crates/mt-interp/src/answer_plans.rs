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
//! **Applying** ([`Interpreter::apply_plan`]) is the first step of an offer point: the first entry that
//! selects the exception's class, names an offered restart, brings what that restart declares and is not
//! used up runs the restart at the signal point. The class and its superclasses are read as slots;
//! nothing is sent, so none of the program's code decides (§19.12.6). The counts belong to the
//! activation of the governed block, so a retry, which enters the block again, has new ones; a count is
//! raised by the ordinary store of the attempt all the same. Two callers: `Interpreter::offer_point`,
//! for the plan of a process body, which is asked for the body of a task scope too (§10.8), or of a
//! transaction's scope ([`governing`]), and the search for a
//! handler, for the plan of an inner `atomic:`, which has no boundary, and for that of the body of a task
//! scope ([`Interpreter::ask_flattened`], [`Interpreter::ask_scopes_below`]).
//!
//! **The selectors** are kept as class objects and schemas, never as names and never as the
//! `ExceptionSet` they were written with: a class that is bound to another name, or a set that is
//! changed later, leaves the plan as it is.

use mt_authority::boundary::Recipient;
use mt_authority::{Access, AccessFault, Resolution};
use mt_bytecode::layout::method;
use mt_core::layout::{
    answer_plan, answer_plan_row, class_object, failure_description, offer_description,
    offered_restart, well_known_classes,
};
use mt_core::{Oop, Pid, Tag};
use mt_heap::Heap;
use mt_process::{FaultCompletion, Marker, Pending, Process};

use crate::capture::{self, capture_plan};
use crate::declarations::{arguments_satisfy, satisfies};
use crate::offers::Offered;
use crate::primitives::{PrimCall, PrimResult, symbol_arg};
use crate::runtime::{rt_bytes, rt_int, rt_set_owned_slot, rt_set_slot, rt_slot, small};
use crate::transactions::{InAttempt, Mode};
use crate::{Interpreter, Step, VmError, local_grants};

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
/// receiver's entries before those of the argument, and `OfferDescription >> primPlanChoosing: index with:
/// anArray`, a plan that answers a lapsed offer in another execution (§19.12.11).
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
        2 => read_answer(interp, heap, process, call)?,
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
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<Result<Entries, Refusal>, VmError> {
    let invalid = |text| Ok(Err(Refusal::Invalid(text)));
    // The plan keeps both. Interning is a GC point, so everything is read after it.
    if symbol_arg(interp, heap, process, call, 0)?.is_none() {
        return invalid("an entry has a kind of selector");
    }
    if symbol_arg(interp, heap, process, call, 2)?.is_none() {
        return invalid("the name of a restart is a Symbol");
    }
    let heap = &*heap;
    let [kind, selector, name, arguments, bound] = [0, 1, 2, 3, 4].map(|i| call.arg(process, i));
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

/// The entry of a plan derived from a lapsed offer (§19.12.11; ADR-041 F): the restart of the number
/// `index` that the offer lists, for exactly the class of the failure it was made for, by its tag where
/// the class has a schema.
fn read_answer(
    interp: &mut Interpreter,
    heap: &Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<Result<Entries, Refusal>, VmError> {
    let invalid = |text| Ok(Err(Refusal::Invalid(text)));
    let offer = call.receiver(process);
    let [index, arguments] = [0, 1].map(|i| call.arg(process, i));
    if !interp.is_instance_of_well_known(heap, offer, well_known_classes::OFFER_DESCRIPTION)
        || heap.tag(offer) != Tag::VALUE
    {
        return invalid("a plan is derived from the description of an offer");
    }
    let restarts = heap.slot(offer, offer_description::ROWS);
    let Some(restart) = (index.small_integer_value())
        .and_then(|i| usize::try_from(i - 1).ok())
        .filter(|&i| i < heap.len(restarts))
    else {
        return invalid("the offer lists no such restart");
    };
    if !interp.is_array(heap, arguments) {
        return invalid("the arguments of a restart are an Array");
    }
    let n = interp.logical_len(heap, arguments);
    let arguments = match crate::primitives::read_arguments(interp, heap, process, arguments, n) {
        Ok(arguments) => arguments,
        Err(fault) => return Ok(Err(fault.into())),
    };
    let restart = heap.slot(restarts, restart);
    let row: Vec<Oop> = (0..offered_restart::LENGTH)
        .map(|i| heap.slot(restart, i))
        .collect();
    if !arguments_satisfy(interp, heap, row[offered_restart::DECLARATION], &arguments) {
        return invalid("the arguments are not what the restart declares");
    }
    let summary = heap.slot(offer, offer_description::SUMMARY);
    let class = heap.slot(summary, failure_description::EXCEPTION_CLASS);
    let (kind, selector) = match established_schema(interp, heap, class)? {
        Some(schema) => ("tag", schema),
        None => ("exactly", class),
    };
    let Some(kind) = interp.symbol_named(heap, kind) else {
        return Err(VmError::Layout("an image without the selectors of a plan"));
    };
    interp
        .scratch
        .extend([kind, row[offered_restart::NAME], small(1), selector]);
    interp.scratch.extend(arguments);
    Ok(Ok(Entries::One(None)))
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

/// Why `plan`, the one of a parallel operation, or `nil`, did not answer the failure that
/// `description` tells of, for the text of the operation's failure: the first entry that selects the
/// exception names a restart that was not on offer, or brings what that restart does not take. `None`
/// where no entry selects it, which the plan says itself, and where the class is not known. Reads
/// descriptions alone; nothing is sent.
pub(crate) fn why_unanswered(
    interp: &Interpreter,
    heap: &Heap,
    plan: Oop,
    description: Oop,
) -> Result<Option<String>, VmError> {
    let Some(rows) = rows(interp, heap, plan) else {
        return Ok(None);
    };
    let word =
        |oop: Oop| rt_bytes(heap, oop).map(|bytes| format!("#{}", String::from_utf8_lossy(bytes)));
    let offer = rt_slot(heap, description, failure_description::LAPSED_OFFER)?;
    let offer = interp
        .is_instance_of_well_known(heap, offer, well_known_classes::OFFER_DESCRIPTION)
        .then_some(offer);
    let (class, offered) = match offer {
        Some(offer) => {
            let summary = rt_slot(heap, offer, offer_description::SUMMARY)?;
            let listed = rt_slot(heap, offer, offer_description::ROWS)?;
            let class = rt_slot(heap, summary, failure_description::EXCEPTION_CLASS)?;
            let rows = (0..heap.len(listed)).map(|i| heap.slot(listed, i));
            (Some(class), rows.collect::<Vec<Oop>>())
        }
        None => {
            let name = rt_slot(heap, description, failure_description::CLASS_NAME)?;
            let name = rt_bytes(heap, name).map(String::from_utf8_lossy)?;
            (interp.global_class_object(heap, &name), Vec::new())
        }
    };
    let Some(class) = class.filter(|&class| is_exception_class(interp, heap, class)) else {
        return Ok(None);
    };
    let mut served = None;
    for entry in 0..heap.len(rows) {
        let row = heap.slot(rows, entry);
        if !selects(interp, heap, row, class)? {
            continue;
        }
        let name = heap.slot(row, answer_plan_row::RESTART);
        let chosen = word(name)?;
        let same =
            |&&each: &&Oop| interp.same_name(heap, heap.slot(each, offered_restart::NAME), name);
        let Some(&restart) = offered.iter().find(same) else {
            let names = (offered.iter())
                .map(|&each| word(heap.slot(each, offered_restart::NAME)))
                .collect::<Result<Vec<_>, _>>()?;
            return Ok(Some(if names.is_empty() {
                format!("the answer plan chooses {chosen}, and nothing was offered")
            } else {
                let names = names.join(", ");
                format!("the answer plan chooses {chosen}, and offered was {names}")
            }));
        };
        let arguments = heap.slot(row, answer_plan_row::ARGUMENTS);
        let arguments = (0..heap.len(arguments)).map(|i| heap.slot(arguments, i));
        // As an offer lists it, for `#resume` too: a pair of name and kind for each parameter.
        let declared = heap.slot(restart, offered_restart::DECLARATION);
        let kinds: Vec<Oop> = (0..heap.len(declared))
            .map(|i| heap.slot(heap.slot(declared, i), 1))
            .collect();
        if kinds.len() != arguments.len() {
            return Ok(Some(format!(
                "the answer plan chooses {chosen} with {} argument(s), and it takes {}",
                arguments.len(),
                kinds.len()
            )));
        }
        let wrong = (kinds.iter().zip(arguments).enumerate())
            .find(|&(_, (&kind, argument))| !satisfies(interp, heap, kind, argument));
        if let Some((at, (&kind, _))) = wrong {
            // A compound kind, an Array, is told by its place alone.
            let kind = word(kind)
                .map(|kind| format!(" {kind}"))
                .unwrap_or_default();
            return Ok(Some(format!(
                "the answer plan chooses {chosen}, and its argument {} is not of the declared kind{kind}",
                at + 1
            )));
        }
        // It fits, so it had served as often as it may. A later entry may say more.
        served.get_or_insert(chosen);
    }
    Ok(served.map(|chosen| format!("the answer plan's {chosen} had served as often as it may")))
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

/// The activation that carries the plan of a governed block: of the scope above the abort boundary
/// `base`, or of the body of the process (`None`). A closed child's entry lies directly above its
/// boundary; for a transaction the block of [`Interpreter::apply_plan`]'s corpus form,
/// `[ aBlock privateGovernedBy: aPlan ]`, lies between. An inner `atomic:` begins further up.
pub(crate) fn governing(process: &Process, base: Option<usize>) -> Option<usize> {
    let marked = |i: usize, body| {
        (process.frames.get(i)).is_some_and(|f| f.marker == Marker::Governed { body })
    };
    match base {
        Some(boundary) => (boundary + 1..=boundary + 2).find(|&i| marked(i, false)),
        None => (0..process.frames.len()).find(|&i| marked(i, true)),
    }
}

/// Whether the activation `index` carries the plan of a block that the search for a handler asks on its
/// way: an inner `atomic:` evaluated in place, which has no boundary (§18.1, §19.12.4), or the body of a
/// task scope ([`governs_scope_body`]).
pub(crate) fn governs_in_place(process: &Process, index: usize) -> bool {
    let boundary = |distance| {
        (index.checked_sub(distance)).filter(|&i| process.frames[i].marker == Marker::AbortBoundary)
    };
    process.frames[index].marker == Marker::Governed { body: false }
        && (boundary(1).or_else(|| boundary(2)))
            .is_none_or(|boundary| governing(process, Some(boundary)) != Some(index))
}

/// Whether the activation `index` carries the plan of the body of a task scope (§19.12.4): it lies above
/// the scope's boundary, with the block of `TaskScope class >> governed:by:` between.
pub(crate) fn governs_scope_body(process: &Process, index: usize) -> bool {
    process.frames[index].marker == Marker::Governed { body: false }
        && (index.checked_sub(2)).is_some_and(|i| process.frames[i].marker == Marker::ScopeBoundary)
}

impl Interpreter {
    /// The plan of a block that is no scope of an abort boundary, whose activation is `governed`, is
    /// asked for the signal `exception` is in, which is about to leave the block (§19.12.4, §19.12.6):
    /// `None` when no entry applies, and the search goes on. The plan of a task scope's body is not
    /// asked here for a `Warning` or a `Notification`: a handler outside may take it, and its default
    /// action may go on ([`ask_scopes_below`](Self::ask_scopes_below)).
    pub(crate) fn ask_flattened(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        exception: Oop,
        governed: usize,
    ) -> Option<Step> {
        if governs_scope_body(process, governed) && self.has_quiet_default(heap, exception) {
            return None;
        }
        self.ask_plan_at(heap, process, exception, governed)
    }

    /// Whether `exception` is a `Warning` or a `Notification`, whose default action goes on unless a class
    /// overrides it (§18.1, §19.12.4).
    pub(crate) fn has_quiet_default(&self, heap: &Heap, exception: Oop) -> bool {
        self.is_kind_of_global(heap, exception, "Warning")
            || self.is_kind_of_global(heap, exception, "Notification")
    }

    /// The plans of the task scopes whose bodies lie below the frame `below` are asked, from the innermost
    /// outwards, for the signal `exception` is in (§19.12.4), before the process's own. An `Error` that
    /// is about to end the body of a scope inside them comes here, for the search asks no handler beyond
    /// that scope; and a `Warning` or a `Notification` whose default action is about to end the process.
    pub(crate) fn ask_scopes_below(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        exception: Oop,
        mut below: usize,
    ) -> Option<Step> {
        loop {
            below = (0..below)
                .rev()
                .take_while(|&i| process.frames[i].marker != Marker::AbortBoundary)
                .find(|&i| governs_scope_body(process, i))?;
            let applied = self.ask_plan_at(heap, process, exception, below);
            if applied.is_some() {
                return applied;
            }
        }
    }

    /// The plan that the activation `governed` carries is asked for the signal `exception` is in, with the
    /// restarts established in its block.
    fn ask_plan_at(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        exception: Oop,
        governed: usize,
    ) -> Option<Step> {
        let applied = (self.offered_restarts(heap, process, exception, Some(governed), true))
            .and_then(|offered| self.apply_plan(heap, process, exception, governed, &offered));
        applied.unwrap_or_else(|error| Some(Step::Error(error)))
    }

    /// The same for each such block between the frames `from` and `handler`, innermost first, which the
    /// signal at `from` leaves because the handler that forwards lies below them: the signal of an
    /// `outer`, or that of a reconstruction. The frame `raised` lies in every block that is asked: `from`
    /// itself, or after `pass` that of the signal it forwards (§19.12.4). The first abort boundary
    /// between ends the row: the exception crosses it before anything beyond is asked (§18.5).
    pub(crate) fn ask_flattened_above(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        exception: Oop,
        mut from: usize,
        raised: usize,
        handler: usize,
    ) -> Option<Step> {
        loop {
            from = (handler + 1..from)
                .rev()
                .take_while(|&i| process.frames[i].marker != Marker::AbortBoundary)
                .find(|&i| i < raised && governs_in_place(process, i))?;
            let applied = self.ask_flattened(heap, process, exception, from);
            if applied.is_some() {
                return applied;
            }
        }
    }

    /// Applies the first applicable entry of the plan that the activation `governed` carries to what
    /// its block offers for the signal `exception` is in (§19.12.6): its restart is invoked at the
    /// signal point, or the signal resumed for `#resume`. `None` when no entry applies; then nothing
    /// has changed.
    pub(crate) fn apply_plan(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        exception: Oop,
        governed: usize,
        offered: &Offered,
    ) -> Result<Option<Step>, VmError> {
        if offered.frames.is_empty() {
            return Ok(None);
        }
        let Some((rows, counts)) = self.governing_plan(heap, process, governed)? else {
            return Ok(None);
        };
        let class = self.class_of(heap, exception)?;
        for entry in 0..heap.len(rows) {
            let row = heap.slot(rows, entry);
            let applied = rt_int(heap, counts, entry)?;
            // A bound beyond the small integers is never reached.
            let bound = heap.slot(row, answer_plan_row::BOUND).small_integer_value();
            if bound.is_some_and(|bound| applied >= bound) || !selects(self, heap, row, class)? {
                continue;
            }
            let Some(restart) = self.fitting(heap, process, offered, row) else {
                continue;
            };
            let arguments = heap.slot(row, answer_plan_row::ARGUMENTS);
            // The process's own Array, which an attempt it is older than logs.
            if let Err(fault) = rt_set_owned_slot::<_, mt_heap::ByFlag>(
                &mut InAttempt::access(&mut process.attempt),
                &self.authority,
                heap,
                counts,
                entry,
                small(applied + 1),
            ) {
                let completion = FaultCompletion::PushValue;
                return Ok(Some(self.raise_fault(heap, process, fault, completion)));
            }
            let frame = process.frame_ref(offered.frames[restart]);
            let standard = offered.row(restart)[offered_restart::STANDARD] == self.true_object();
            let pending = if standard {
                Pending::Resume {
                    signal: frame,
                    value: heap.slot(arguments, 0),
                    evaluate: false,
                }
            } else {
                Pending::Restart { frame, arguments }
            };
            return Ok(Some(self.unwind(heap, process, pending)));
        }
        Ok(None)
    }

    /// The rows of the plan that the activation `governed` carries, and the Array of its counts; `None`
    /// before the block begins. Any method may name the marker's primitive, so nothing is taken for granted:
    /// an activation governs only with a plan as its first argument and, in the temporary after its
    /// arguments, an Array that the process can write, with a number for each entry
    /// (`AnswerPlan >> privateCounts`).
    fn governing_plan(
        &self,
        heap: &Heap,
        process: &mut Process,
        governed: usize,
    ) -> Result<Option<(Oop, Oop)>, VmError> {
        let code = process.frames[governed].code;
        let parameters = rt_int(heap, code, method::NUM_ARGS)?;
        if parameters == 0 || rt_int(heap, code, method::NUM_TEMPS)? <= parameters {
            return Ok(None);
        }
        let plan = self.read_temp(heap, process, governed, 0)?;
        let counts = self.read_temp(heap, process, governed, parameters as usize)?;
        let Some(rows) = rows(self, heap, plan) else {
            return Ok(None);
        };
        // Its own, and one that can be written: a refused store would be an error of this very block, which
        // asks for the plan again.
        let own = self.is_instance_of_well_known(heap, counts, well_known_classes::ARRAY)
            && heap.tag(counts) != Tag::VALUE
            && matches!(
                mt_authority::judged_at_once(|| {
                    local_grants::resolve_object_of(self, heap, process, counts, Access::Write)
                }),
                Ok(Resolution::Plain | Resolution::ValidateStores(_))
            );
        let counted = own
            && heap.len(counts) >= heap.len(rows)
            && (0..heap.len(rows)).all(|entry| {
                let applied = heap.slot(counts, entry).small_integer_value();
                applied.is_some_and(|applied| Oop::small_integer(applied + 1).is_some())
            });
        Ok(counted.then_some((rows, counts)))
    }

    /// The offered restart that the entry `row` answers with: the one of its name, if the arguments are
    /// of the declared kinds and each may be passed to this process (§19.12.5).
    fn fitting(
        &self,
        heap: &Heap,
        process: &Process,
        offered: &Offered,
        row: Oop,
    ) -> Option<usize> {
        let name = self.name_to_compare(heap, heap.slot(row, answer_plan_row::RESTART));
        let arguments = heap.slot(row, answer_plan_row::ARGUMENTS);
        let arguments: Vec<Oop> = (0..heap.len(arguments))
            .map(|i| heap.slot(arguments, i))
            .collect();
        let restart =
            (0..offered.frames.len()).find(|&i| offered.row(i)[offered_restart::NAME] == name)?;
        let recipient = Recipient::Child(Pid(process.pid));
        let admissible = |&value: &Oop| capture::admissible(self, heap, value, recipient).is_ok();
        let row = offered.row(restart);
        let declared = row[offered_restart::DECLARATION];
        // The row of `#resume` has the one kind of the resumption value in this place.
        let fits = if row[offered_restart::STANDARD] == self.true_object() {
            matches!(arguments[..], [value] if satisfies(self, heap, declared, value))
        } else {
            arguments_satisfy(self, heap, declared, &arguments)
        };
        (fits && arguments.iter().all(admissible)).then_some(restart)
    }
}

impl Offered {
    /// What the block says of its restart `index`, an `offered_restart`.
    fn row(&self, index: usize) -> &[Oop] {
        &self.rows[index * offered_restart::LENGTH..][..offered_restart::LENGTH]
    }
}

/// Whether the entry `row` selects an exception of exactly `class` (§19.12.6).
fn selects(interp: &Interpreter, heap: &Heap, row: Oop, class: Oop) -> Result<bool, VmError> {
    let selector = heap.slot(row, answer_plan_row::SELECTOR);
    Ok(
        match rt_bytes(heap, heap.slot(row, answer_plan_row::SELECTOR_KIND))? {
            b"every" => true,
            b"exactly" => selector == class,
            b"tag" => established_schema(interp, heap, class)? == Some(selector),
            _ => {
                let mut at = class;
                while !at.is_null() && at != interp.nil {
                    if (0..heap.len(selector)).any(|i| heap.slot(selector, i) == at) {
                        return Ok(true);
                    }
                    at = rt_slot(heap, at, class_object::SUPERCLASS)?;
                }
                false
            }
        },
    )
}

/// Whether `oop` is an integer of at least 1, of whatever size (§1.8.4), and completed: a plan keeps it.
fn is_bound(interp: &Interpreter, heap: &Heap, oop: Oop) -> bool {
    match oop.small_integer_value() {
        Some(n) => n >= 1,
        // Two's complement, little-endian: the last byte has the sign.
        None => {
            interp.is_instance_of_well_known(heap, oop, well_known_classes::LARGE_INTEGER)
                && heap.is_completed(oop)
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
