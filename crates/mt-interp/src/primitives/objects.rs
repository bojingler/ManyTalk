//! Objects, reflection, behaviours and values (`corpus/PRIMITIVES.md` "Objects and reflection",
//! "Values").

use mt_authority::{AccessFault, read_slot_resolving};
use mt_bytecode::layout::{block, method};
use mt_core::layout::{
    IMAGE_SHARED_TAG, class_object, footprint_descriptor_object as fd, global_binding,
    method_dictionary, special_objects, well_known_classes,
};
use mt_core::{Branch, ClassIndex, Format, Oop, Tag};
use mt_heap::method_dictionary::{
    Inserted, MIN_CAPACITY, MethodDictionary, capacity_for, has_room, shrunk_capacity,
};
use mt_heap::{AllocRequest, Heap};
use mt_process::{CopyBegun, FaultCompletion, Marker, NativeKind, Process};

use super::{PrimCall, PrimResult, fault, int_arg, read_arguments};
use crate::placeholders::global_names;
use crate::protected::RawOperation;
use crate::runtime::{AllocFault, rt_int, rt_set_slot, rt_slot, small, symbol_is};
use crate::send::{Resolved, malformed_dictionary};
use crate::transactions::{InAttempt, Mode};
use crate::{Interpreter, VmError};

type Out = Result<PrimResult, VmError>;

fn ret(v: Oop) -> Out {
    Ok(PrimResult::Return(v))
}

fn is_completed_value(heap: &Heap, oop: Oop) -> bool {
    oop.is_reference() && heap.branch(oop) == Branch::Value && heap.is_completed(oop)
}

/// `IdentityObject >> =`, the default between two identity objects: identity (§1.7.4). A send of
/// `=` with a value on either side reaches no method (`Interpreter::equality_send`); for a value
/// receiver of a method of another selector that names the primitive (any method may name any
/// primitive, §28.3), value equality as the send answers it (§1.7.3, §1.8.4).
pub fn semantic_equal(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let (a, b) = (call.receiver(process), call.arg(process, 0));
    let equal = a == b
        || ((a.is_immediate() || is_completed_value(heap, a))
            && interp
                .values
                .semantic_equal(heap, a, b)
                .map_err(|e| VmError::comparison(heap, e))?);
    ret(interp.boolean(equal))
}

/// `IdentityObject >> hash`, the default of the identity branch: the identity hash (§2.2). A
/// value's `hash` and every `identityHash` reach no method (`Interpreter::protected_hash`); a value
/// receiver of a method of another selector that names the primitive answers its semantic hash
/// (§1.7.5), and construction storage, which has none yet, fails into the body.
pub fn semantic_hash(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let a = call.receiver(process);
    if a.is_reference() && heap.branch(a) == Branch::Value && !heap.is_completed(a) {
        return Ok(PrimResult::Fail);
    }
    ret(small(i64::from(interp.identity_hash(heap, a))))
}

/// `Object >> class`.
pub fn object_class(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    ret(interp.class_of(heap, call.receiver(process))?)
}

/// `SystemChange class >> classOf: anObject` (slice WS-MV3b, its second review): the class of the
/// argument — what `Object >> class` answers for its receiver — read without a message to it, so
/// that a process can tell an object of an evaluation's own class from the kernel's without
/// running that class's code (a subclass's `class` could answer anything, in the asking process).
pub fn object_class_of(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    ret(interp.class_of(heap, call.arg(process, 0))?)
}

/// `Object >> isReadOnly`: completed values and other `Tag::VALUE` objects.
pub fn object_is_read_only(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let a = call.receiver(process);
    let read_only = a.is_immediate() || (a.is_reference() && heap.tag(a) == Tag::VALUE);
    ret(interp.boolean(read_only))
}

/// `Object >> basicIsInRegion` (slice WS-K75; the administrator's decision D180, `deepCopy`'s test
/// of what it copies): whether the receiver is an identity object of a region — its tag names a
/// subdivision (`Tag::subdivision_index`): region 0 (§3.4.1), a shared region (§4.14.5), or a
/// region a process or an actor owns and its subdivisions (§4.2, §4.3, §14.1). A deep copy copies
/// such an object when it reaches it, reading it through the barrier as any read does, and answers
/// everything else as itself: an immediate, a value or a read-only identity object (`Tag::VALUE`)
/// and runtime-protected storage (`Tag::RUNTIME`: classes, methods, contexts, processes, futures,
/// task scopes, `SharedReference`s). Whether the caller may read the receiver is not asked. One
/// header load, never the receiver's contents nor the authority tables, so it never waits.
///
/// The row is `objectIsOwned`'s, at the same index (slices WS-L1a and WS-K73, never released): that
/// primitive asked whether the caller held the receiver as its own (`mt_authority::holds_as_own`),
/// the test D180 replaced by read access.
pub fn object_is_in_region(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let a = call.receiver(process);
    let in_region = a.is_reference()
        && heap.branch(a) == Branch::Identity
        && heap.tag(a).subdivision_index().is_some();
    ret(interp.boolean(in_region))
}

/// `Object >> basicIsShared` (slice WS-K72; the administrator's decision D178): whether another
/// execution may write the receiver's slots — an identity object of region 0 or of a live shared
/// region of ordinary objects, whose slots are shared locations ([`mt_authority::shares`], the test
/// `shallowCopy` makes; §3.4.1, §4.14.5; ADR-019 J.3). `copy` makes such a receiver's copy inside
/// `Transaction atomic:`, so that its slots and its collection's array are read in one view, and a
/// deep copy that is about to read such an object walks its whole graph inside one (D180).
/// False for an immediate, a value or read-only literal (tag 1), runtime-protected storage
/// (tag 0: a class, a method, a `SharedReference`) and the caller's or another execution's own
/// objects. One header load and a constant test for region 0; for any other tag one atomic load of
/// the shared tags' filter, the authority tables' read lock only on a hit — never the receiver's
/// contents, and no lock while no shared region lives (the filter's bits alias tags modulo 16384,
/// so an owned object's tag may share one). A basic method of the corpus, not to be overridden.
pub fn object_is_shared(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let shared = mt_authority::shares(&interp.authority, heap, call.receiver(process));
    ret(interp.boolean(shared))
}

/// `Object >> basicIsProtected` (§28.2): whether the receiver is a protected runtime object, of which
/// nothing is copied and into which no reflection stores ([`crate::protected`]). Its class alone
/// decides. A deep copy keeps such an object as it is, and refuses one that it is asked for itself.
pub fn object_is_protected(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let receiver = call.receiver(process);
    ret(interp.boolean(interp.is_protected(heap, receiver)))
}

/// `Object >> perform:withArguments:`: a flat re-dispatch. A selector under construction is refused: its
/// characters can still change, which nothing that keeps it, the method cache among them, would see (§1.3).
pub fn perform_with_arguments(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let (selector, array) = (call.arg(process, 0), call.arg(process, 1));
    if !interp.is_instance_of_well_known(heap, selector, well_known_classes::SYMBOL)
        || !heap.is_completed(selector)
        || !interp.is_array(heap, array)
    {
        return Ok(PrimResult::Fail);
    }
    let arity = interp.selector_arity(heap, selector)?;
    // The Array's logical size (RV-PF6's finding 3; `Interpreter::logical_len`).
    if interp.logical_len(heap, array) != arity {
        return Ok(PrimResult::Fail);
    }
    // Through the barrier with the caller's authority, before anything is sent.
    let arguments = match read_arguments(interp, heap, process, array, arity) {
        Ok(arguments) => arguments,
        Err(f) => return Ok(fault(interp, heap, process, call, f)),
    };
    process.stack.truncate(call.base);
    process.stack.extend(arguments);
    Ok(PrimResult::Control(
        interp.send(heap, process, selector, arity, None),
    ))
}

pub(crate) fn instance_size(heap: &Heap, oop: Oop) -> usize {
    heap.class_index_of(oop)
        .and_then(|c| heap.classes().get(c))
        .map_or(0, |r| r.instance_size as usize)
}

/// How many of them a program reaches by number ([`instance_size`]): all, but for the hidden ones of
/// the layout stress (a test build).
pub(crate) fn declared_size(interp: &Interpreter, heap: &Heap, oop: Oop) -> usize {
    let class = heap.class_index_of(oop);
    class.map_or(0, |class| interp.declared_size(heap, class))
}

/// `Object >> instVarAt:` through the barrier, in mode `M` (ADR-019 C.5, C.11): a reflective
/// read sees the attempt's view — a region-0 object's slot is read through the attempt's mode,
/// its own redo first —, as the bytecode read does.
pub fn inst_var_at<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let receiver = call.receiver(process);
    let Some(index) = int_arg(call, process, 0) else {
        return Ok(PrimResult::Fail);
    };
    if !receiver.is_reference()
        || index < 1
        || index as usize > declared_size(interp, heap, receiver)
    {
        return Ok(PrimResult::Fail);
    }
    let slot = interp.slot_of_number(heap, heap.class_index(receiver), index as usize - 1);
    read_variable::<M>(interp, heap, process, call, slot)
}

/// `Object >> instVarNamed:at:` (§28.1; slice WS-LY5) through the barrier, in mode `M`: the variable is
/// found by its name and read at once, so that no change of the class's layout (§28.3) lies between
/// the two, as one may between a number that a program has computed and `instVarAt:`. The second
/// argument is the number that the caller knows it by, which decides between two variables of one
/// name, 0 for none. Fails for a name that the receiver's class has no variable of, and for what is
/// no String or Symbol.
pub fn inst_var_named<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    match variable_named(interp, heap, process, call) {
        Ok(Some(slot)) => read_variable::<M>(interp, heap, process, call, slot),
        Ok(None) => Ok(PrimResult::Fail),
        Err(f) => Ok(fault(interp, heap, process, call, f)),
    }
}

/// The slot of the receiver's variable that the first argument names; `None` without one.
fn variable_named(
    interp: &Interpreter,
    heap: &Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<Option<usize>, AccessFault> {
    let (receiver, name) = (call.receiver(process), call.arg(process, 0));
    let is_name = [well_known_classes::SYMBOL, well_known_classes::STRING]
        .iter()
        .any(|&class| interp.is_instance_of_well_known(heap, name, class));
    if !receiver.is_reference() || !is_name {
        return Ok(None);
    }
    let name = string_bytes(interp, heap, process, name)?;
    let class = heap.class_index(receiver);
    let number = int_arg(call, process, 1).and_then(|number| usize::try_from(number - 1).ok());
    Ok(interp.slot_of_variable(heap, class, &name, number))
}

fn read_variable<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    slot: usize,
) -> Out {
    let receiver = call.receiver(process);
    let read = read_slot_resolving(
        &mut M::access(&mut process.attempt),
        &interp.authority,
        &mut process.authority,
        heap,
        receiver,
        slot,
    );
    match read {
        Ok(v) => ret(v),
        Err(AccessFault::NoSuchSlot) => Ok(PrimResult::Fail),
        Err(f) => Ok(fault(interp, heap, process, call, f)),
    }
}

/// `Object >> instVarAt:put:` through the barrier, in mode `M` (ADR-019 C.5): inside an attempt
/// the store into an owned object older than the attempt is undo-logged, the attempt's own
/// objects are written in place, and a region-0 store is buffered for the commit (WS-T2.2).
pub fn inst_var_at_put<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let receiver = call.receiver(process);
    if let Some(refused) = refuse_raw_store(interp, heap, process, call) {
        return refused;
    }
    let Some(index) = int_arg(call, process, 0) else {
        return Ok(PrimResult::Fail);
    };
    // D47 (ADR-023 A.3, A.6; slice WS-W2.1): a `#weak` class has no named instance variable —
    // every reader refuses one —, so the bound below fails every index of a weak object and this
    // never writes a weak slot: reflection places a value there only through `basicAt:put:`,
    // which refuses it.
    if !interp.is_closure(heap, receiver)
        && (!receiver.is_reference()
            || index < 1
            || index as usize > declared_size(interp, heap, receiver))
    {
        return Ok(PrimResult::Fail);
    }
    // A closure has no named slot; every index of one is refused where the store is.
    let slot = heap.class_index_of(receiver).map_or(0, |class| {
        interp.slot_of_number(heap, class, (index - 1).max(0) as usize)
    });
    let value = call.arg(process, 1);
    write_variable::<M>(interp, heap, process, call, slot, value)
}

/// `Object >> instVarNamed:at:put:` (§28.1; slice WS-LY5) through the barrier, in mode `M`: see
/// [`inst_var_named`].
pub fn inst_var_named_put<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    if let Some(refused) = refuse_raw_store(interp, heap, process, call) {
        return refused;
    }
    match variable_named(interp, heap, process, call) {
        Ok(Some(slot)) => {
            let value = call.arg(process, 2);
            write_variable::<M>(interp, heap, process, call, slot, value)
        }
        Ok(None) => Ok(PrimResult::Fail),
        Err(f) => Ok(fault(interp, heap, process, call, f)),
    }
}

/// The refusal of a reflective store into `call`'s receiver where that is a protected runtime object
/// (§28.2), before anything else is asked.
#[inline]
fn refuse_raw_store(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Option<Out> {
    let receiver = call.receiver(process);
    if !receiver.is_reference() {
        return None;
    }
    let class = heap.class_index(receiver);
    interp.refuse_raw(heap, process, call, class, RawOperation::Store)
}

/// Stores `value` into the receiver's named slot `slot`, and answers it.
fn write_variable<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    slot: usize,
    value: Oop,
) -> Out {
    let receiver = call.receiver(process);
    // Slice WS-K40 (§6.8.1, §28.2): a closure's slots are the runtime's alone
    // (`Interpreter::is_closure`); `BlockClosure` names no instance variable, so this is the
    // refusal of every index, before the bound.
    if interp.is_closure(heap, receiver) {
        return Ok(fault(interp, heap, process, call, AccessFault::Ownership));
    }
    // D47 (ADR-023 A.3, D.1; slice WS-W2.2): an ephemeron's key, its first named slot, refuses a
    // value before any change, as a weak slot does — the reflective store of the key, which
    // `Ephemeron >> setKey:value:` makes itself; the value part takes any object.
    if slot == 0
        && heap.format(receiver) == Format::Ephemeron
        && let Some(refusal) = weak_store_refusal(interp, heap, receiver, value, " as its key")
    {
        return interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::INVALID_ARGUMENT,
            &refusal,
        );
    }
    // ADR-037 F.3 (slice WS-Y2): the store in the mode's form, its off form testing nothing.
    let written = mt_authority::write_slot_resolving_as::<_, M::Store>(
        &mut M::access(&mut process.attempt),
        &interp.authority,
        &mut process.authority,
        heap,
        receiver,
        slot,
        value,
    );
    match written {
        Ok(()) => ret(value),
        Err(AccessFault::NoSuchSlot) => Ok(PrimResult::Fail),
        Err(f) => Ok(fault(interp, heap, process, call, f)),
    }
}

/// The numbers of the receiver's variables behind those of the class that argument `after` names, all
/// for `nil`, as [`Interpreter::slot_of_number`] takes them; none for what has no named variable. `None`
/// where the argument is neither.
fn variables_behind(
    interp: &Interpreter,
    heap: &Heap,
    process: &Process,
    call: &PrimCall,
    after: usize,
) -> Option<std::ops::Range<usize>> {
    let (receiver, after) = (call.receiver(process), call.arg(process, after));
    let size = |class| interp.declared_size(heap, class);
    let first = if after == interp.nil {
        0
    } else {
        size(interp.recorded_behavior_index(heap, after)?)
    };
    // A closure has slots of the runtime's own, which no name tells of.
    if !receiver.is_reference() || interp.is_closure(heap, receiver) {
        return Some(0..0);
    }
    let all = size(heap.class_index(receiver));
    Some(first.min(all)..all)
}

/// The slot of the receiver's variable `number`, from 0, and what it holds.
fn variable_at<M: Mode>(
    interp: &Interpreter,
    heap: &Heap,
    process: &mut Process,
    receiver: Oop,
    number: usize,
) -> Result<(usize, Oop), AccessFault> {
    let slot = interp.slot_of_number(heap, heap.class_index(receiver), number);
    let access = &mut M::access(&mut process.attempt);
    let authority = &mut process.authority;
    read_slot_resolving(access, &interp.authority, authority, heap, receiver, slot)
        .map(|held| (slot, held))
}

/// `Object >> basicNamedSlotsAfter:names:` (§28.1, §28.3; slice WS-LY5): what the receiver's variables
/// hold behind those of a class of its line, all for `nil`, in one step: a fresh Array, in the order of the
/// variables, and with a true second argument each after its name. A loop that reads them one by one
/// may have a change of the layout, or of the names, between two of them.
pub fn named_slots<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(numbers) = variables_behind(interp, heap, process, call, 0) else {
        return Ok(PrimResult::Fail);
    };
    let receiver = call.receiver(process);
    let named = call.arg(process, 1) == interp.boolean(true);
    let mark = interp.scratch.len();
    let names = if named && !numbers.is_empty() {
        interp.names_of_variables(heap, heap.class_index(receiver))
    } else {
        Vec::new()
    };
    for number in numbers {
        match variable_at::<M>(interp, heap, process, receiver, number) {
            Ok((_, value)) => {
                interp.scratch.extend(names.get(number));
                interp.scratch.push(value);
            }
            Err(f) => {
                interp.scratch.truncate(mark);
                return Ok(fault(interp, heap, process, call, f));
            }
        }
    }
    let count = interp.scratch.len() - mark;
    let array = interp.new_array(heap, process, count);
    if let Ok(array) = array {
        for k in 0..count {
            rt_set_slot(heap, array, k, interp.scratch[mark + k])?;
        }
    }
    interp.scratch.truncate(mark);
    ret(array?)
}

/// `Object >> basicReplaceNamedSlots:by:from:to:after:` (§28.3; slice WS-LY5): a walk that read the
/// receiver's variables behind those of a class of its line, all for `nil`, into the first Array, and sends
/// in between, stores what it has made for each. Entries `from` to `to` are made and not yet stored: where a
/// variable holds one of the first Array, that of the second is stored, in one step for all of them. A
/// name or a number may mean another variable by then, so the place is found by what lies there.
///
/// Each variable is stored into once. Where a new element is itself an old one behind `to`, its turn
/// would find it again, so nothing is stored, and the answer is `false`: the entries wait for that
/// one's turn. An element that no variable holds any more is passed over, for its variable was removed, or has been
/// stored into meanwhile.
pub fn replace_named_slots<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    if let Some(refused) = refuse_raw_store(interp, heap, process, call) {
        return refused;
    }
    let [olds, news] = [call.arg(process, 0), call.arg(process, 1)];
    if !interp.is_array(heap, olds) || !interp.is_array(heap, news) {
        return Ok(PrimResult::Fail);
    }
    let count = interp.logical_len(heap, olds);
    let range = [2, 3].map(|i| int_arg(call, process, i).and_then(|at| usize::try_from(at).ok()));
    let [Some(from @ 1..), Some(to)] = range else {
        return Ok(PrimResult::Fail);
    };
    if interp.logical_len(heap, news) != count || from > to || to > count {
        return Ok(PrimResult::Fail);
    }
    let Some(numbers) = variables_behind(interp, heap, process, call, 4) else {
        return Ok(PrimResult::Fail);
    };
    let mut arrays = Vec::with_capacity(2);
    for (array, range) in [(olds, from - 1..count), (news, from - 1..to)] {
        match super::read_elements(interp, heap, process, array, range) {
            Ok(elements) => arrays.push(elements),
            Err(f) => return Ok(fault(interp, heap, process, call, f)),
        }
    }
    let (made, still_to_come) = arrays[0].split_at(to + 1 - from);
    let news = &arrays[1];
    let comes_again = |(new, old): (&Oop, &Oop)| new != old && still_to_come.contains(new);
    if news.iter().zip(made).any(comes_again) {
        return ret(interp.boolean(false));
    }
    let receiver = call.receiver(process);
    // All of them are looked up before the first store, for a new one may be another's old one.
    let mut stores = Vec::new();
    let mut found = vec![false; made.len()];
    // One entry at its place still, which is the rule: then no other variable is asked. An object that
    // several variables held has as many entries.
    let own = numbers.start + from - 1;
    if from == to && own < numbers.end {
        match variable_at::<M>(interp, heap, process, receiver, own) {
            Ok((slot, held)) if held == made[0] => {
                found[0] = true;
                stores.push((slot, held, 0));
            }
            Ok(_) => {}
            Err(f) => return Ok(fault(interp, heap, process, call, f)),
        }
    }
    // Then those in front too, for the changed class may have given a variable to the one above.
    for number in numbers.clone().chain(0..numbers.start) {
        let behind = number >= numbers.start;
        if found.iter().all(|found| *found) && (from == to || !behind) {
            break;
        }
        let (slot, held) = match variable_at::<M>(interp, heap, process, receiver, number) {
            Ok(read) => read,
            Err(f) => return Ok(fault(interp, heap, process, call, f)),
        };
        let own = number
            .checked_sub(numbers.start + from - 1)
            .filter(|_| behind);
        if own.is_some_and(|at| at >= made.len() && arrays[0].get(at) == Some(&held)) {
            continue; // its own turn comes
        }
        let at = own.filter(|&at| made.get(at) == Some(&held)).or_else(|| {
            let mut entries = (0..made.len()).filter(|&at| behind || !found[at]);
            entries.find(|&at| made[at] == held)
        });
        if let Some(at) = at {
            found[at] = true;
            stores.push((slot, held, at));
        }
    }
    for (slot, held, at) in stores {
        if news[at] == held {
            continue;
        }
        match write_variable::<M>(interp, heap, process, call, slot, news[at])? {
            PrimResult::Return(_) => {}
            other => return Ok(other),
        }
    }
    ret(interp.boolean(true))
}

/// The refusal of a store of `value` into a slot of the weak object `receiver` (the owner's
/// decision D47 on ADR-023's question 2, A.3; slice WS-W2.1; row `R-28.4-03`) — since slice
/// WS-W2.2 into an ephemeron's key too (D.1; row `R-28.4-04`) —, or `None` when the slot takes
/// it: `nil` — a slot written `nil` is empty, as a cleared one reads, and the collector clears an
/// ephemeron's key to `nil` — and every identity object, a read-only one included. Every value is
/// refused, decided by the referent's header branch and never by `isValue`, which a class may
/// redefine: an immediate, `true`, `false`, a String, a Symbol, construction storage and every
/// completed value, one embedding identity objects included. A deferred reference, which only a
/// speculative attempt holds, is refused too: the signal drops the attempt, and the inline send
/// decides on the resolved value (ADR-022 B.2). The text is `WeakArray >> at:put:`'s — with
/// `what` " as its key", `Ephemeron >> setKey:value:`'s —, so that reflection refuses as the
/// corpus's own store does. The caller tests the receiver's format first.
fn weak_store_refusal(
    interp: &Interpreter,
    heap: &Heap,
    receiver: Oop,
    value: Oop,
    what: &str,
) -> Option<String> {
    let refused = match value.kind() {
        mt_core::OopKind::Reference => value != interp.nil && heap.branch(value) == Branch::Value,
        _ => true,
    };
    // A stand-in (ADR-T01 D.4) is `==` to every other of its OID and timeline, as an equal value is:
    // the slot would be cleared while the program still holds one that it takes for the same.
    if !refused && value.is_reference() && heap.is_remote(value) {
        return Some(format!(
            // ADR-023 A.3.
            "{} refuses a stand-in of a remote object{what} (an instance of {}): another one may stand for the same object, so its lifetime says nothing",
            interp.class_name_of(heap, receiver),
            interp.class_name_of(heap, value)
        ));
    }
    refused.then(|| {
        format!(
            // ADR-023 A.3, D47.
            "{} refuses a value{what} (an instance of {}): a value has no lifetime to end",
            interp.class_name_of(heap, receiver),
            interp.class_name_of(heap, value)
        )
    })
}

/// Number of indexed slots of `oop` as Smalltalk sees them (0 for immediates and objects
/// without indexed part; `basicResize:` may have shrunk the count below the physical one). A
/// `FootprintDescriptor`'s last one is not among them: it holds what the footprint covers
/// (`footprint_descriptor_object::COVERED`).
pub(super) fn indexed_size(interp: &Interpreter, heap: &Heap, oop: Oop) -> usize {
    if !oop.is_reference() {
        // An immediate Float has the one word of its datum, as the object of another has.
        return usize::from(oop.is_small_float());
    }
    let len = interp.logical_len(heap, oop);
    match heap.format(oop) {
        Format::Bytes | Format::Words => len,
        _ => {
            let named = instance_size(heap, oop);
            let hidden = len == fd::SLOT_COUNT
                && named == fd::NAMED_SLOTS
                && interp.global_class(heap, global_names::FOOTPRINT_DESCRIPTOR)
                    == Some(heap.class_index(oop));
            let len = if hidden { fd::READABLE_SLOTS } else { len };
            len.saturating_sub(named)
        }
    }
}

/// Why an access to an indexed slot did not happen. Nothing was changed.
enum Unmade {
    /// The primitive fails, and its method's body says why: no such slot, or nothing that it takes.
    Fails,
    /// The barrier refuses it, or the process has to wait for something first.
    Fault(AccessFault),
    /// A weak slot refuses the value, with this text (D47).
    Value(String),
}

impl Unmade {
    /// The barrier's answer `denied`; `None` where the access is to be made again at once.
    fn of(denied: mt_authority::Denied) -> Option<Unmade> {
        use mt_authority::Denied;
        Some(match denied {
            Denied::Retry => return None,
            Denied::Fault(AccessFault::NoSuchSlot) => Unmade::Fails,
            Denied::Fault(fault) => Unmade::Fault(fault),
            Denied::Wait(lease) => Unmade::Fault(AccessFault::Coordinate(lease)),
            Denied::Turn => Unmade::Fault(AccessFault::Turn),
            Denied::HeldBack(mark) => Unmade::Fault(AccessFault::HeldBack(mark)),
        })
    }
}

/// What the indexed slot of `call`'s receiver holds that its first argument names, through the
/// barrier in mode `M` (ADR-019 C.5, C.11; see [`inst_var_at`]): bytes and words as Integers.
#[inline]
fn read_element<M: Mode>(
    interp: &Interpreter,
    heap: &Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<Oop, Unmade> {
    let receiver = call.receiver(process);
    let index = int_arg(call, process, 0).ok_or(Unmade::Fails)?;
    if let Some(value) = receiver.small_float_value() {
        return Some(word_element(value.to_bits()))
            .filter(|element| index == 1 && !element.is_null())
            .ok_or(Unmade::Fails);
    }
    if !receiver.is_reference()
        || index < 1
        || index as usize > indexed_size(interp, heap, receiver)
    {
        return Err(Unmade::Fails);
    }
    let i = index as usize - 1;
    let format = heap.format(receiver);
    loop {
        let access = &mut M::access(&mut process.attempt);
        let (tables, authority) = (&interp.authority, &mut process.authority);
        let read = match format {
            Format::Bytes => mt_authority::read_byte(access, tables, authority, heap, receiver, i)
                .map(|b| small(i64::from(b))),
            Format::Words => mt_authority::read_word(access, tables, authority, heap, receiver, i)
                .map(word_element),
            _ => {
                let slot = instance_size(heap, receiver) + i;
                mt_authority::read_slot(access, tables, authority, heap, receiver, slot)
            }
        };
        match read {
            Ok(value) if value.is_null() => return Err(Unmade::Fails),
            Ok(value) => return Ok(value),
            Err(denied) => {
                if let Some(unmade) = Unmade::of(denied) {
                    return Err(unmade);
                }
            }
        }
    }
}

/// A word of an object of words as a program reads it; null where no SmallInteger holds it.
fn word_element(word: u64) -> Oop {
    Oop::small_integer(word as i64).unwrap_or(Oop::NULL)
}

/// Stores `call`'s second argument into the indexed slot of its receiver that the first names,
/// through the barrier in mode `M` (ADR-019 C.5; see [`inst_var_at_put`]): a byte or word write is
/// logged by its 64-bit unit. Since slice WS-W2.1 a slot of a weak object refuses a value before any
/// change, decided by the referent's branch (D47; [`weak_store_refusal`]) — one test of the format
/// the store reads anyway, so an ordinary store pays nothing for it.
#[inline]
fn store_element<M: Mode>(
    interp: &Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<Oop, Unmade> {
    let receiver = call.receiver(process);
    let value = call.arg(process, 1);
    let index = int_arg(call, process, 0).ok_or(Unmade::Fails)?;
    if receiver.is_small_float() && index == 1 {
        let word = value.small_integer_value();
        word.and_then(|w| u64::try_from(w).ok())
            .ok_or(Unmade::Fails)?;
        // What the barrier answers for the object of another Float, a completed value.
        return Err(Unmade::Fault(AccessFault::Immutable));
    }
    if !receiver.is_reference()
        || index < 1
        || index as usize > indexed_size(interp, heap, receiver)
    {
        return Err(Unmade::Fails);
    }
    // Slice WS-K40 (§6.8.1, §28.2): a closure's slots are the runtime's alone
    // (`Interpreter::is_closure`) — a closure's copy given another context of its own process as
    // its outer one wrote that context's argument slots.
    if interp.is_closure(heap, receiver) {
        return Err(Unmade::Fault(AccessFault::Ownership));
    }
    let i = index as usize - 1;
    let format = heap.format(receiver);
    // D47 (ADR-023 A.3; slice WS-W2.1): a weak slot refuses a value, before any change. An
    // ephemeron's key is its first named slot and an indexed slot lies after the named ones (the
    // store below writes `instance_size + i`), so this never writes the key (slice WS-W2.2): the
    // value part takes any object.
    if format == Format::Weak
        && let Some(refusal) = weak_store_refusal(interp, heap, receiver, value, "")
    {
        return Err(Unmade::Value(refusal));
    }
    let number = value.small_integer_value();
    loop {
        let access = &mut M::access(&mut process.attempt);
        let (tables, authority) = (&interp.authority, &mut process.authority);
        let stored = match format {
            Format::Bytes => {
                let byte = number.and_then(|b| u8::try_from(b).ok());
                let byte = byte.ok_or(Unmade::Fails)?;
                mt_authority::write_byte(access, tables, authority, heap, receiver, i, byte)
            }
            Format::Words => {
                let word = number.and_then(|w| u64::try_from(w).ok());
                let word = word.ok_or(Unmade::Fails)?;
                mt_authority::write_word(access, tables, authority, heap, receiver, i, word)
            }
            // ADR-037 F.3 (slice WS-Y2): the store in the mode's form, its off form testing nothing.
            _ => {
                let slot = instance_size(heap, receiver) + i;
                mt_authority::write_slot_as::<_, M::Store>(
                    access, tables, authority, heap, receiver, slot, value,
                )
            }
        };
        match stored {
            Ok(()) => return Ok(value),
            Err(denied) => {
                if let Some(unmade) = Unmade::of(denied) {
                    return Err(unmade);
                }
            }
        }
    }
}

/// `Object >> basicAt:` ([`read_element`]).
pub fn basic_at<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    match read_element::<M>(interp, heap, process, call) {
        // §28.1: no program gets an activation's environment. A block names one, and nothing else that can be read.
        Ok(value)
            if interp.is_closure(heap, call.receiver(process))
                && interp.is_environment(heap, value) =>
        {
            Ok(fault(interp, heap, process, call, AccessFault::Ownership))
        }
        Ok(value) => ret(value),
        Err(unmade) => signal_unmade(interp, heap, process, call, unmade),
    }
}

/// `Object >> basicAt:put:` ([`store_element`]).
pub fn basic_at_put<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    if let Some(refused) = refuse_raw_store(interp, heap, process, call) {
        return refused;
    }
    match store_element::<M>(interp, heap, process, call) {
        Ok(value) => ret(value),
        Err(unmade) => signal_unmade(interp, heap, process, call, unmade),
    }
}

fn signal_unmade(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    unmade: Unmade,
) -> Out {
    match unmade {
        Unmade::Fails => Ok(PrimResult::Fail),
        Unmade::Fault(f) => Ok(fault(interp, heap, process, call, f)),
        Unmade::Value(refusal) => interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::INVALID_ARGUMENT,
            &refusal,
        ),
    }
}

/// `at:` of an indexed collection, whose body is `^ self basicAt: index` (slice WS-SP1; D276): the
/// element, where that send would find it at once. In every other case the primitive fails, and the
/// body sends `basicAt:`, which refuses, waits or signals as it always did and from the same place:
/// a refusal comes before any effect, so the access may be tried again. An object whose class has a
/// `basicAt:` of its own is such a case ([`Interpreter::elements_are_plain`]).
pub fn element_at<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    if interp.elements_are_plain(heap, call.receiver(process))
        && let Ok(value) = read_element::<M>(interp, heap, process, call)
    {
        return ret(value);
    }
    Ok(PrimResult::Fail)
}

/// `at:put:` of an indexed collection, whose body is `^ self basicAt: index put: anObject`, as
/// [`element_at`] is `at:`.
pub fn element_at_put<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    if interp.elements_are_plain(heap, call.receiver(process))
        && let Ok(value) = store_element::<M>(interp, heap, process, call)
    {
        return ret(value);
    }
    Ok(PrimResult::Fail)
}

/// For some of the classes last asked for, whether their instances take `basicAt:` and `basicAt:put:`
/// for the primitives of these names, as the code epoch `epoch` has them: every installation of a
/// method moves the epoch.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct PlainElements {
    epoch: u64,
    /// By [`place`](Self::place): a class as [`plain`](Self::plain) writes it, with the low bit set
    /// where it has an access of its own; 0 where none is known.
    classes: [u32; 16],
}

impl PlainElements {
    /// Spread by multiplication, for classes that are used together lie at regular distances: the
    /// well-known `Array` and `LiteralArray` 64 apart.
    #[inline]
    fn place(class: ClassIndex) -> usize {
        (class.get().wrapping_mul(0x9E37_79B1) >> 28) as usize
    }

    #[inline]
    fn plain(class: ClassIndex) -> u32 {
        (class.get() + 1) << 1
    }

    /// Whether `class` is known to be plain.
    #[inline]
    fn has(&self, class: ClassIndex, epoch: u64) -> bool {
        self.epoch == epoch && self.classes[Self::place(class)] == Self::plain(class)
    }

    /// Whether `class` is known to have an access of its own.
    fn has_own(&self, class: ClassIndex, epoch: u64) -> bool {
        self.epoch == epoch && self.classes[Self::place(class)] == Self::plain(class) | 1
    }

    fn add(&mut self, class: ClassIndex, epoch: u64, plain: bool) {
        if self.epoch != epoch {
            *self = PlainElements::default();
            self.epoch = epoch;
        }
        self.classes[Self::place(class)] = Self::plain(class) | u32::from(!plain);
    }
}

impl Interpreter {
    /// Whether a send of `basicAt:` or `basicAt:put:` to `receiver` runs `Object`'s primitive. A class
    /// may define either anew, and `at:` has to send it then.
    #[inline]
    fn elements_are_plain(&mut self, heap: &Heap, receiver: Oop) -> bool {
        if !receiver.is_reference() {
            return false;
        }
        let (class, epoch) = (heap.class_index(receiver), self.code_epoch());
        self.plain_elements.has(class, epoch) || self.find_plain_elements(heap, class, epoch)
    }

    #[cold]
    #[inline(never)]
    fn find_plain_elements(&mut self, heap: &Heap, class: ClassIndex, epoch: u64) -> bool {
        if self.plain_elements.has_own(class, epoch) {
            return false;
        }
        let Ok(object) = self.class_object(heap, class) else {
            return false;
        };
        // `basicAt:` looks at what a block names ([`basic_at`]), so `at:` has to send it.
        let of_block = self.well_known_class(well_known_classes::BLOCK_CLOSURE) == Some(class);
        let plain = !of_block && [
            (self.selectors.basic_at, "basicAt"),
            (self.selectors.basic_at_put, "basicAtPut"),
        ]
        .into_iter()
        .all(|(selector, primitive)| {
            // An image without the Symbol has no such method.
            !selector.is_null()
                && matches!(
                    self.lookup_cached(heap, object, selector),
                    Ok(Some((_, Resolved::Primitive(id)))) if self.registry.entry(id).name == primitive
                )
        });
        self.plain_elements.add(class, epoch, plain);
        plain
    }
}

/// `Object >> basicSize`.
pub fn basic_size(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    ret(small(
        indexed_size(interp, heap, call.receiver(process)) as i64
    ))
}

/// `Object >> shallowCopy`: a writable copy where a new instance of its class would go
/// ([`Interpreter::copy_target`]): in the current allocation domain, refused before allocation when
/// the selected region is sealed or no longer the process's (§4.12.2), an exception's in the
/// default domain then; values and immediates answer themselves. Under a selected allocation lease
/// the copy is fresh storage the destination owns from allocation on, so each reference copied into
/// it must pass `Recipient::Owner` of the destination's domain (ADR-018 C.3): a child-private object, or any
/// other the destination's graph may not hold, ends the copy with `BoundaryViolation` before the
/// store (§4.21.7; F-34.3-096) — otherwise the copy would launder it into fresh storage, which
/// store validation then admits unwalked. A copy refused after its allocation, by such a reference
/// or by a fault at the read of a shared receiver's slot, gives the quota its charge back
/// ([`Interpreter::refund_refused`]; §28.2).
///
/// **The four steps of §28.2.** The destination is asked first, before a field is read, and a second time once
/// every field is read and validated: what is allocated between the two is storage of the copy and becomes an
/// object of the region as the second question admits it, or is dropped. Only a shared region can answer the two
/// differently. Another execution may lend it meanwhile, and nobody but the process itself lends, seals or gives
/// away one of its own. No safepoint lies between the second question and the answer.
///
/// A wait for a grant has the send issued again from its start, and what is behind the copy isn't done twice
/// ([`CopyBegun`]). One whose read waits has its destination's admission behind it: to ask again would cost it
/// the turn of its slot. One that waits at its acceptance holds its storage, filled, and reads no field again.
///
/// Its allocation and its fill in mode `M`'s form (ADR-037 F.3; slice WS-Y4, the review RV-Y4's
/// N3): `::<Plain>` the global path and the stores with no test of `--low-latency`,
/// `::<PlainLowLatency>` the local route and the engaged stores with none; a shared receiver's
/// copy (`copy_shared`) tests the switch as before.
pub fn shallow_copy<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let receiver = call.receiver(process);
    if !receiver.is_reference() {
        return ret(receiver);
    }
    let class = heap.class_index(receiver);
    if let Some(refused) = interp.refuse_raw(heap, process, call, class, RawOperation::Copy) {
        return refused;
    }
    // A value and a copy of it are one (§28.2), nil, true and false among them (D190 (2)), whatever their tag says in
    // a hand-built image; and a stand-in is its remote object's. A read-only identity object has the tag of a
    // completed value and is none: its copy is a new, writable object.
    if is_completed_value(heap, receiver)
        || heap.is_remote(receiver)
        || interp.is_singleton_class(class)
    {
        return ret(receiver);
    }
    let target = match process.copying.take() {
        None => interp.copy_target(heap, process, receiver)?,
        Some(CopyBegun::Admitted) => interp.destination_of_begun_copy(process)?,
        Some(CopyBegun::Filled(copy)) => return accept_copy(interp, heap, process, copy),
    };
    // Authority check on the contents before copying (protected receivers fail; every slot
    // of an object with lent ranges, ADR-018 B.4 step 4).
    if let Err(f) = crate::local_grants::resolve_object_of(
        interp,
        heap,
        process,
        receiver,
        mt_authority::Access::Read,
    ) {
        return Ok(copy_read_fault(interp, heap, process, call, target, f));
    }
    let len = interp.logical_len(heap, receiver);
    let rule = interp.fill_rule(target);
    let request = AllocRequest::new(heap.class_index(receiver), heap.format(receiver), len)
        .in_branch(heap.branch(receiver))
        .with_tag(target.tag);
    let copy = interp.alloc_as::<M::Store>(heap, process, request)?;
    let receiver = call.receiver(process);
    // ADR-019 C.11: the copy is the current frame's allocation — inside an attempt its own —, so
    // the fill is the trusted store; the receiver's slots, bytes and words are plain loads, which
    // is what the attempt's mode makes of owner-only storage (C.1). A receiver whose slots are
    // shared locations — a region-0 object's or a shared region's (J.3, region 0 included;
    // `resolve_object`'s audit, WS-A9.4) — is read slot by slot, or 64-bit unit by unit, through
    // the process's mode: `Plain`'s versioned reads, an attempt's view (its own redo first), a
    // conflict retrying the attempt.
    let shared = mt_authority::shares(&interp.authority, heap, receiver);
    let copied = if shared {
        // The allocation was a point at which this worker may have stopped, and a loan may have begun.
        match crate::local_grants::resolve_again(
            interp,
            heap,
            process,
            receiver,
            mt_authority::Access::Read,
        ) {
            // No resize reaches an object of a shared region; if one did, the copy would begin again.
            Ok(()) if interp.logical_len(heap, receiver) != len => {
                interp.refund_refused(heap, process, copy);
                return shallow_copy::<M>(interp, heap, process, call);
            }
            Ok(()) => copy_shared(interp, heap, process, receiver, copy, len, rule),
            Err(f) => Ok(Err(f)),
        }
    } else {
        copy_owned::<M>(interp, heap, receiver, copy, len, rule).map(Ok)
    };
    if !matches!(copied, Ok(Ok(()))) {
        interp.refund_refused(heap, process, copy);
    }
    match copied? {
        Ok(()) if target.is_shared() => accept_copy(interp, heap, process, copy),
        Ok(()) => ret(copy),
        Err(f) => Ok(copy_read_fault(interp, heap, process, call, target, f)),
    }
}

/// The `fault` of [`shallow_copy`]'s read of its receiver (§28.2, step 2). If it waits, `target` has admitted the
/// copy.
#[cold]
fn copy_read_fault(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    target: crate::allocation::AllocTarget,
    f: AccessFault,
) -> PrimResult {
    let answer = fault(interp, heap, process, call, f);
    if target.is_shared() && process.attempt.is_none() && matches!(answer, PrimResult::Park(_)) {
        process.copying = Some(CopyBegun::Admitted);
    }
    answer
}

/// The acceptance of [`shallow_copy`] (§28.2, step 4) into the selected shared region, as `new` is accepted there:
/// `copy`, filled, is the region's from here on, or waits for the grant that excludes it, or is dropped.
fn accept_copy(interp: &mut Interpreter, heap: &mut Heap, process: &mut Process, copy: Oop) -> Out {
    let Err(refused) = interp.alloc_target(heap, process) else {
        return ret(copy);
    };
    if let AllocFault::RegionLent(AccessFault::Coordinate(lease)) = refused
        && process.attempt.is_none()
    {
        // Its reads are made, so others need not wait for them. An allocation waits in no order (§4.14.5).
        interp.release_ticket(process);
        let answer = interp.park_on_local_grant(heap, process, lease);
        process.copying = Some(CopyBegun::Filled(copy));
        return Ok(answer);
    }
    Err(refused.into())
}

/// [`shallow_copy`]'s copy of `len` slots (bytes, words) of `receiver`, owner-only storage, into
/// its fresh `copy`: plain loads, each reference filled under `rule` in mode `M`'s store form.
#[inline(always)]
fn copy_owned<M: Mode>(
    interp: &Interpreter,
    heap: &mut Heap,
    receiver: Oop,
    copy: Oop,
    len: usize,
    rule: mt_authority::Resolution,
) -> Result<(), VmError> {
    match heap.format(receiver) {
        Format::Bytes => {
            let bytes = heap.bytes(receiver)[..len].to_vec();
            heap.set_bytes(copy, &bytes);
        }
        Format::Words => {
            for i in 0..len {
                let w = heap.word(receiver, i);
                heap.set_word(copy, i, w);
            }
        }
        _ => {
            for i in 0..len {
                let v = rt_slot(heap, receiver, i)?;
                interp.fill_slot_as::<M::Store>(heap, rule, copy, i, v)?;
            }
        }
    }
    Ok(())
}

/// [`shallow_copy`]'s copy of `len` slots (bytes, words) of `receiver`, a region-0 or shared
/// region's object, into its fresh `copy` (ADR-019 J.3, C.11): each slot or 64-bit unit read
/// through the process's mode — one shared access each —, each reference filled under `rule`.
/// The fault of a read (`Conflict` inside an attempt) for the caller to raise.
fn copy_shared(
    interp: &Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    receiver: Oop,
    copy: Oop,
    len: usize,
    rule: mt_authority::Resolution,
) -> Result<Result<(), AccessFault>, VmError> {
    let tables = &interp.authority;
    let t = mt_authority::Trusted::primitive();
    match heap.format(receiver) {
        Format::Bytes => {
            let bytes = match mt_authority::bytes_in_trusted(
                &mut InAttempt::access(&mut process.attempt),
                tables,
                heap,
                receiver,
                t,
            ) {
                Ok(bytes) => bytes[..len.min(bytes.len())].to_vec(),
                Err(f) => return Ok(Err(f)),
            };
            heap.set_bytes(copy, &bytes);
        }
        Format::Words => {
            for i in 0..len {
                let read = mt_authority::read_unit_trusted(
                    &mut InAttempt::access(&mut process.attempt),
                    tables,
                    heap,
                    receiver,
                    i,
                    t,
                );
                match read {
                    Ok(w) => heap.set_word(copy, i, w),
                    Err(f) => return Ok(Err(f)),
                }
            }
        }
        _ => {
            for i in 0..len {
                let read = mt_authority::read_shared_location_trusted(
                    &mut InAttempt::access(&mut process.attempt),
                    tables,
                    heap,
                    receiver,
                    i,
                    t,
                );
                match read {
                    Ok(v) => interp.fill_slot(heap, rule, copy, i, v)?,
                    Err(f) => return Ok(Err(f)),
                }
            }
        }
    }
    Ok(Ok(()))
}

fn class_kind(heap: &Heap, class: Oop) -> Result<i64, VmError> {
    rt_int(heap, class, class_object::KIND)
}

/// The receiver of a behavior primitive when it is a recorded class or metaclass
/// ([`Interpreter::is_recorded_behavior`]), `None` otherwise (slice WS-K34; §28.2, §28.3). Every
/// behavior primitive reads its receiver's slots — and the arrays and objects they name — by
/// trusted access, and neither the receiver's class nor its shape tells a class: a method may name
/// any primitive, so the receiver may be any object, a runtime-protected one among them, and an
/// instance of a metaclass made by `basicNew` has a class's shape with slots its maker chose. Such
/// a receiver fails into the method body.
fn recorded_receiver(
    interp: &Interpreter,
    heap: &Heap,
    process: &Process,
    call: &PrimCall,
) -> Option<Oop> {
    let class = call.receiver(process);
    interp.is_recorded_behavior(heap, class).then_some(class)
}

/// `Ok(PrimResult::Fail)` unless the receiver is a recorded behavior ([`recorded_receiver`]).
macro_rules! recorded_receiver_or_fail {
    ($interp:expr, $heap:expr, $process:expr, $call:expr) => {
        match recorded_receiver($interp, $heap, $process, $call) {
            Some(class) => class,
            None => return Ok(PrimResult::Fail),
        }
    };
}

/// `Behavior >> basicNew`, allocating in mode `M`'s form (ADR-037 F.3, ADR-030 J.4 (a); slice
/// WS-Y4, the review RV-Y3's F7): `::<Plain>`, the row's function, tests nothing — the global
/// path, main's —; `::<PlainLowLatency>`, the on twin's (`LOW_LATENCY_FUNS`), the local route
/// with no test of the switch.
pub fn basic_new<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    new_instance::<M>(interp, heap, process, call, 0)
}

/// `Behavior >> basicNew:`, allocating in mode `M`'s form as [`basic_new`].
pub fn basic_new_size<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    match int_arg(call, process, 0) {
        Some(n) if n >= 0 => new_instance::<M>(interp, heap, process, call, n as usize),
        _ => Ok(PrimResult::Fail),
    }
}

/// Whether the class of `index` is `RemoteObject` or `RemoteStandIn` (well-known classes 80–81;
/// ADR-T01 B.1, D.2): abstract both, never instantiated by `basicNew`.
fn is_remote_root(interp: &Interpreter, index: mt_core::ClassIndex) -> bool {
    interp.well_known_class(well_known_classes::REMOTE_OBJECT) == Some(index)
        || interp.well_known_class(well_known_classes::REMOTE_STAND_IN) == Some(index)
}

fn new_instance<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    indexed: usize,
) -> Out {
    let class = call.receiver(process);
    // Slice WS-K34 (m4): a recorded class or metaclass, never one forged by `basicNew`, whose
    // `CLASS_INDEX` would name the class to instantiate and whose `KIND` would say it is not
    // abstract (a forged class naming `Boolean`'s index answered a Boolean).
    let Some(index) = interp.recorded_behavior_index(heap, class) else {
        return Ok(PrimResult::Fail);
    };
    // §28.2; nil, true and false are the one instance of their class each (D190 (2)), so that is among
    // those that are refused here.
    if let Some(refused) = interp.refuse_raw(heap, process, call, index, RawOperation::Instance) {
        return refused;
    }
    let abstract_root = interp.well_known_class(well_known_classes::OBJECT) == Some(index);
    // ADR-T01 B.1, D.2 (slice tessera-hood-standin): the third root is abstract, and the stand-ins'
    // protocol is never instantiated — a stand-in is `standInNew`'s alone.
    if abstract_root
        || is_remote_root(interp, index)
        || class_kind(heap, class)? == class_object::KIND_ABSTRACT
    {
        return Ok(PrimResult::Fail);
    }
    // A selected region that is sealed or no longer the process's refuses here, before the
    // allocation (§4.12.2), all but exceptions and construction storage; the default domain and a
    // lease's fresh storage are looked up nowhere.
    let tag = interp.instance_target(heap, process, class)?.tag;
    let object = interp.alloc_instance_as::<M::Store>(heap, process, index, indexed, tag)?;
    ret(object)
}

/// `Behavior >> superclass` (a recorded behavior only, slice WS-K34).
pub fn behavior_superclass(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let class = recorded_receiver_or_fail!(interp, heap, process, call);
    ret(rt_slot(heap, class, class_object::SUPERCLASS)?)
}

/// `Behavior >> name`: the name Symbol, or `'Foo class'` for a metaclass (a recorded behavior
/// only, slice WS-K34).
pub fn behavior_name(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let class = recorded_receiver_or_fail!(interp, heap, process, call);
    defined_name(interp, heap, process, class)
}

/// `Behavior class >> nameOf: aBehavior` (slice WS-K43; ADR-021 C.5, C.6; §28.6.6): the name the
/// argument was defined and bound under — what `behaviorName` answers for its receiver, the NAME
/// slot's Symbol or `'Foo class'` for a metaclass — read without a message to it, so that the
/// tools name a class whose class side overrides `name` (legal Smalltalk, D6) by its binding's
/// name. The receiver plays no part; anything but a recorded behavior fails into the body.
pub fn behavior_name_of(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(class) = recorded_argument(interp, heap, process, call) else {
        return Ok(PrimResult::Fail);
    };
    defined_name(interp, heap, process, class)
}

/// The argument of one of `Behavior class`'s `…Of:` primitives when it is a recorded class or
/// metaclass ([`Interpreter::is_recorded_behavior`]), `None` otherwise (slice WS-K43): the
/// receiver plays no part, and the argument is read by trusted access as a behavior primitive
/// reads its receiver ([`recorded_receiver`]).
fn recorded_argument(
    interp: &Interpreter,
    heap: &Heap,
    process: &Process,
    call: &PrimCall,
) -> Option<Oop> {
    let class = call.arg(process, 0);
    interp.is_recorded_behavior(heap, class).then_some(class)
}

/// `Behavior class >> packageOf: aBehavior` (slice WS-K43; ADR-021 C.6, ADR-035 B.5): what
/// `behaviorPackage` answers for its receiver — the PACKAGE slot's Symbol, `nil` for a class
/// declared at run time — read without a message to the argument, so that a class-side override of
/// `package` decides neither the class's files nor the kernel's refusals.
pub fn behavior_package_of(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(class) = recorded_argument(interp, heap, process, call) else {
        return Ok(PrimResult::Fail);
    };
    ret(rt_slot(heap, class, class_object::PACKAGE)?)
}

/// `Behavior class >> categoryOf: aBehavior` (slice WS-K43): what `behaviorCategory` answers for
/// its receiver — the class header's `#category` — read without a message to the argument, so that
/// a class-side override of `category` is never written into the class's file.
pub fn behavior_category_of(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(class) = recorded_argument(interp, heap, process, call) else {
        return Ok(PrimResult::Fail);
    };
    ret(rt_slot(heap, class, class_object::CATEGORY)?)
}

/// `Behavior class >> commentOf: aBehavior` (slice WS-K43): what `behaviorComment` answers for its
/// receiver — the class comment, `''` when none — read without a message to the argument, so that
/// a class-side override of `comment` is never written into the class's file.
pub fn behavior_comment_of(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(class) = recorded_argument(interp, heap, process, call) else {
        return Ok(PrimResult::Fail);
    };
    let comment = rt_slot(heap, class, class_object::COMMENT)?;
    if comment.is_null() || comment == interp.nil {
        return ret(interp.new_string(heap, process, "")?);
    }
    ret(comment)
}

/// The defined name of a recorded behavior: its NAME slot, or for a metaclass its sole instance's
/// followed by `' class'` (`behaviorName`, `behaviorNameOf`).
fn defined_name(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    class: Oop,
) -> Out {
    let name = rt_slot(heap, class, class_object::NAME)?;
    if !name.is_null() && name != interp.nil {
        return ret(name);
    }
    let this_class = rt_slot(heap, class, class_object::THIS_CLASS)?;
    if this_class.is_null() || this_class == interp.nil {
        return Ok(PrimResult::Fail);
    }
    let base = rt_slot(heap, this_class, class_object::NAME)?;
    let mut text = String::from_utf8_lossy(crate::runtime::rt_bytes(heap, base)?).into_owned();
    text.push_str(" class");
    ret(interp.new_string(heap, process, &text)?)
}

fn fresh_copy_of_array_slot(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    class: Oop,
    slot: usize,
) -> Out {
    let array = rt_slot(heap, class, slot)?;
    if array.is_null() || array == interp.nil {
        return ret(interp.new_array(heap, process, 0)?);
    }
    let len = heap.len(array);
    ret(interp.copy_array(heap, process, array, len)?)
}

/// `Behavior >> instanceVariableNames` (a recorded behavior only, slice WS-K34).
pub fn behavior_inst_var_names(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let class = recorded_receiver_or_fail!(interp, heap, process, call);
    fresh_copy_of_array_slot(
        interp,
        heap,
        process,
        class,
        class_object::INSTANCE_VARIABLE_NAMES,
    )
}

/// `Behavior >> instanceShape` (slice WS-E8.4; ADR-021 D.6's file writes and D.1's export): the
/// shape of the receiver's instances as far as the runtime records it, as the Symbol a class
/// header's `#type` names it — `#immediate` for the class of an immediate kind (`SmallInteger`,
/// `Character`), else by the instances' heap format `#bytes`, `#words`, `#weak`, `#ephemeron`
/// (since slice WS-W2.2, ADR-023 D.1) or `#compiledMethod`, and `#pointers` for instances of
/// named and indexed slots alike: `#normal` and
/// `#variable` lower to the one format (`mt_boot::heap_format`), and nothing records which of the
/// two a header declared. A metaclass answers its class side's shape, `#pointers`. An immutable
/// read of runtime metadata; fails for a receiver that is not a recorded class or metaclass
/// object (slice WS-K34).
pub fn behavior_instance_shape(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let class = recorded_receiver_or_fail!(interp, heap, process, call);
    let Some((format, _)) = rt_int(heap, class, class_object::FORMAT)
        .ok()
        .and_then(class_object::decode)
    else {
        return Ok(PrimResult::Fail);
    };
    let immediates = heap.classes().immediates();
    let immediate = interp
        .class_index_of_class(heap, class)
        .ok()
        .is_some_and(|index| {
            // Not Float, of which some are objects of words: a program sees them all as these.
            [immediates.small_integer, immediates.character].contains(&Some(index))
        });
    let name: &[u8] = if immediate {
        b"immediate"
    } else {
        match format {
            Format::Pointers => b"pointers",
            Format::Bytes => b"bytes",
            Format::Words => b"words",
            Format::Weak => b"weak",
            Format::Ephemeron => b"ephemeron",
            Format::CompiledCode => b"compiledMethod",
        }
    };
    ret(interp.intern(heap, process, name)?)
}

/// `Behavior >> subclasses`: a fresh copy of the published direct subclasses, read once (ADR-021
/// L.12, slice A11.1, as slice WS-K81 amends it): the `SUBCLASSES` Array holds them in link order
/// with spare room after them ([`crate::subclasses`]), and every publisher of the slot —
/// `publish_new_class`, `classBind` — only appends under the world stop, in place or into a larger
/// Array it then publishes, so the entries below the count read here, before the copy's
/// allocation, never change afterwards: the copy's length and entries come from one published
/// version whatever is appended meanwhile, and the copy is exact, the spare room left out. A
/// recorded behavior only (slice WS-K34).
pub fn behavior_subclasses(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let class = recorded_receiver_or_fail!(interp, heap, process, call);
    let Some(array) = crate::subclasses::array_of(heap, class)? else {
        return ret(interp.new_array(heap, process, 0)?);
    };
    let count = crate::subclasses::count(heap, array);
    ret(interp.copy_array(heap, process, array, count)?)
}

/// `Behavior >> methodDictionary`: a fresh `IdentityDictionary` snapshot, built by a native
/// continuation frame (`IdentityDictionary new:` the count, then one `at:put:` per entry) over a
/// **consistent copy** of the method dictionary (ADR-021 L.12, slice A11.1). The method
/// dictionary is changed in place by its installers (a method replaced or a new entry placed by its
/// selector's hash, the entries after a removed one shifted back; ADR-039 B, slice WS-M1), under
/// the world stop, which waits for this worker's
/// next safepoint; so the primitive copies the published selectors and methods pairwise into one
/// runtime Array before its first send, in one stretch of Rust without a safepoint, re-reading
/// the dictionary after the Array's allocation — a GC point, where a stop may have run — until
/// the dictionary, its arrays and its size are the ones the Array was sized for
/// ([`snapshot_method_dictionary`]). The sends then read the copy only, so an installation or
/// removal between two of them cannot leave a selector without its method, a `nil` key or a size
/// that is not the count in the snapshot. A recorded behavior only (slice WS-K34, M3): a forged
/// one's `METHOD_DICTIONARY` named the arrays the copy read, a `RegionControl`'s protected slots
/// among them.
pub fn behavior_method_dictionary(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    recorded_receiver_or_fail!(interp, heap, process, call);
    let (snapshot, count) = snapshot_method_dictionary(interp, heap, process, call)?;
    process.push_native(
        NativeKind::BuildDictionary {
            dictionary: Oop::NULL,
            snapshot,
            cursor: 0,
            count,
        },
        Marker::None,
        0,
    );
    process.frames.last_mut().expect("just pushed").code = call.method(interp);
    Ok(PrimResult::Pushed)
}

/// The consistent copy [`behavior_method_dictionary`] builds its snapshot from: a runtime Array
/// of `2 × count` slots, `selector, method` pairwise in the dictionary's slot order, and `count`.
/// The receiver is re-read from the stack after every allocation (the collector may have moved it).
fn snapshot_method_dictionary(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<(Oop, u32), VmError> {
    // The dictionary's oops and count; `NULL`s and 0 for a behavior without one.
    let read = |heap: &Heap, process: &Process| {
        MethodDictionary::of_class(heap, call.receiver(process)).map_err(malformed_dictionary)
    };
    let version = |dictionary: &Option<MethodDictionary>| {
        dictionary.map_or(([Oop::NULL; 3], 0), |d| (d.oops(), d.size()))
    };
    for _ in 0..64 {
        let (oops, size) = version(&read(heap, process)?);
        let mark = interp.scratch.len();
        interp.scratch.extend(oops);
        let snapshot = interp.new_runtime_array(heap, process, 2 * size);
        let kept: [Oop; 3] = std::array::from_fn(|i| interp.scratch[mark + i]);
        interp.scratch.truncate(mark);
        let snapshot = snapshot?;
        // Re-read: the allocation was a GC point, where an installer's world stop may have run.
        let current = read(heap, process)?;
        if version(&current) != (kept, size) {
            continue;
        }
        // No safepoint from here to the end of the copy: no publication can complete meanwhile.
        let mut copied = 0;
        if let Some(dictionary) = current {
            for (selector, method) in dictionary.entries(heap) {
                heap.set_slot(snapshot, 2 * copied, selector);
                heap.set_slot(snapshot, 2 * copied + 1, method);
                copied += 1;
            }
        }
        debug_assert_eq!(copied, size, "SIZE counts the dictionary's entries");
        return Ok((snapshot, copied as u32));
    }
    Err(VmError::Layout(
        "method dictionary snapshot: the dictionary kept changing",
    ))
}

/// `Behavior >> primMethodAt:` (a recorded behavior only, slice WS-K34: the lookup reads the
/// dictionary's arrays).
pub fn behavior_method_at(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let class = recorded_receiver_or_fail!(interp, heap, process, call);
    let selector = call.arg(process, 0);
    if !interp.is_instance_of_well_known(heap, selector, well_known_classes::SYMBOL) {
        return Ok(PrimResult::Fail);
    }
    let selector = interp.name_to_compare(heap, selector);
    ret(interp
        .own_method(heap, class, selector)?
        .unwrap_or(interp.nil))
}

/// The protected selectors of every class (§1.7.4): the runtime answers each itself, and no class
/// defines one (`mt_compiler`'s `PROTECTED_SELECTORS`, `Behavior class >> protectedSelectors`).
const PROTECTED_SELECTORS: [&[u8]; 4] = [b"==", b"~~", b"~=", b"identityHash"];

/// The two that are protected for a value besides (§1.7.4): the value branch and `Object`, above
/// both branches, define neither; `IdentityObject` holds the defaults of the identity branch.
const VALUE_SELECTORS: [&[u8]; 2] = [b"=", b"hash"];

/// Whether the recorded behavior `class` is `ancestor` or inherits from it, along its
/// `SUPERCLASS` chain (D141's test; at most 256 steps, as `Interpreter::is_exception_class` walks).
pub(crate) fn descends_from(interp: &Interpreter, heap: &Heap, class: Oop, ancestor: Oop) -> bool {
    if !ancestor.is_reference() || ancestor == interp.nil {
        return false;
    }
    let mut at = class;
    for _ in 0..256 {
        if at == ancestor {
            return true;
        }
        match rt_slot(heap, at, class_object::SUPERCLASS) {
            Ok(superclass) if superclass.is_reference() && superclass != interp.nil => {
                at = superclass;
            }
            _ => return false,
        }
    }
    false
}

/// A behavior's name for a refusal's text: a class's `NAME`, a metaclass's sole instance's with
/// ` class` (its `NAME` is `nil`), `?` for anything else.
pub(crate) fn behavior_text(interp: &Interpreter, heap: &Heap, behavior: Oop) -> String {
    let name = |b: Oop| {
        rt_slot(heap, b, class_object::NAME)
            .ok()
            .filter(|n| interp.is_instance_of_well_known(heap, *n, well_known_classes::SYMBOL))
            .and_then(|n| crate::runtime::rt_bytes(heap, n).ok())
            .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
    };
    if !behavior.is_reference() || !heap.format(behavior).holds_oops() {
        return "?".to_string();
    }
    name(behavior)
        .or_else(|| {
            rt_slot(heap, behavior, class_object::THIS_CLASS)
                .ok()
                .filter(|this| this.is_reference() && *this != interp.nil)
                .and_then(name)
                .map(|n| format!("{n} class"))
        })
        .unwrap_or_else(|| "?".to_string())
}

/// `Behavior >> addSelector:withMethod:` with the code-modification epoch bump (§28.3) and the
/// `ProtectedSemanticsError` rule for the protected selectors (§1.7.4).
pub fn behavior_install_method(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    // §16.8.2 (`crate::progress`): a change of code that keeps discarding a transaction waits.
    if let Some(waits) = interp.code_change_waits(process) {
        return Ok(waits);
    }
    // ADR-035 K.2 (slice WS-MV1, the review's M1): a private primitive method changes code
    // only in the load step or for an announcing caller; elsewhere its body announces.
    if !super::code_change_permitted(interp, heap, process, call) {
        return Ok(PrimResult::Fail);
    }
    // Slice WS-M1 (ADR-039 B): the selector a completed Symbol, whose hash — where the dictionary
    // keeps it — is final; one still under construction (`Symbol basicNew:`) would change its hash,
    // and its bytes, once installed. The interned one is installed, by which every send looks the
    // method up; interning is a GC point, so the arguments are read after it.
    let Some(selector) = super::symbol_arg(interp, heap, process, call, 0)? else {
        return Ok(PrimResult::Fail);
    };
    let (class, new_method) = (call.receiver(process), call.arg(process, 1));
    // Slice WS-K33: the receiver a recorded class or metaclass, never one forged by `basicNew`,
    // whose dictionary's arrays the stores below would otherwise write, whatever they name.
    // Slice WS-K34 (m2): the method one the runtime made — the compilers' and the boot's lowering
    // allocates it runtime-protected after the verifier accepted it —, never a `CompiledMethod
    // basicNew:` filled through the barrier, whose bytecodes nothing verified (§28.3).
    if !interp.is_instance_of_well_known(heap, new_method, well_known_classes::COMPILED_METHOD)
        || !interp.is_runtime_code(heap, new_method)
        || !interp.is_recorded_behavior(heap, class)
    {
        return Ok(PrimResult::Fail);
    }
    if interp.selector_arity(heap, selector)? as i64 != rt_int(heap, new_method, method::NUM_ARGS)?
    {
        return Ok(PrimResult::Fail);
    }
    // The administrator's decision D141 (slice WS-K40; §28.3, active storage safety): a method is
    // installed only in the class it was compiled for (`method::CLASS`) or a subclass of it, so
    // that every method a receiver runs — a super send's too, looked up from that class's
    // superclass — was compiled for an ancestor of the receiver's class, whose instance variables
    // the receiver has. A method compiled for `OrderedCollection` and installed in `BlockClosure`
    // stored a context of the process as a closure's outer one through its receiver-variable
    // store; installed anywhere else it wrote a slot its class gives another meaning.
    let compiled = rt_slot(heap, new_method, method::CLASS)?;
    if !descends_from(interp, heap, class, compiled) {
        let refusal = format!(
            "#{} compiled for {} is not installed in {}: a method is installed only in the class \
             it was compiled for or a subclass of it",
            String::from_utf8_lossy(crate::runtime::rt_bytes(heap, selector)?),
            behavior_text(interp, heap, compiled),
            behavior_text(interp, heap, class),
        );
        return interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::INVALID_ARGUMENT,
            &refusal,
        );
    }
    if let Some(refusal) = protected_selector(interp, heap, class, selector)? {
        process.stack.truncate(call.base - 1);
        return Ok(
            match interp.signal_named(
                heap,
                process,
                global_names::PROTECTED_SEMANTICS_ERROR,
                refusal,
                FaultCompletion::PushValue,
            ) {
                Some(step) => PrimResult::Control(step),
                None => PrimResult::Fail,
            },
        );
    }
    // The code-modification boundary (§28.3, ADR-015 H7): what the change needs is allocated
    // first (a dictionary for a class without one, larger arrays for a full one), then the
    // dictionary is re-read and rewritten with the world stopped, so no worker looks it up half
    // changed and every worker sees the new method once the round is released. A worker that
    // changed the dictionary meanwhile can make the preparation stale: then it is done again.
    loop {
        let mark = interp.scratch.len();
        let prepared = prepare_installation(
            interp,
            heap,
            process,
            call.receiver(process),
            call.arg(process, 0),
        )?;
        let stop = code_stop(interp, heap, process);
        let (class, selector, new_method) = (
            call.receiver(process),
            call.arg(process, 0),
            call.arg(process, 1),
        );
        let installed = install_prepared(interp, &stop, class, selector, new_method, &prepared)?;
        if installed {
            interp.bump_code_epoch();
        }
        drop(stop);
        interp.scratch.truncate(mark);
        if installed {
            return ret(call.receiver(process));
        }
    }
}

/// Why no method of the class or metaclass object `class` has the selector `selector`, where none may
/// (§1.7.4, §28.3). A protected selector is the method of no class, root classes and metaclasses
/// included, and `=` and `hash` are protected in the value branch and at `Object` too. The runtime
/// answers each before the lookup, so a method of one would never run and the reflective queries
/// would report it. The compilers refuse a source of the first four
/// (`PolicyRule::IdentityDefinition`); this refuses the install of any method, one compiled under
/// another selector included.
pub(super) fn protected_selector(
    interp: &Interpreter,
    heap: &Heap,
    class: Oop,
    selector: Oop,
) -> Result<Option<&'static str>, VmError> {
    let one_of = |names: &[&[u8]]| names.iter().any(|s| symbol_is(heap, selector, s));
    Ok(if one_of(&PROTECTED_SELECTORS) {
        Some(
            "==, ~~, ~= and identityHash are operations of the runtime, answered before any \
             lookup: no class defines them",
        )
    } else if one_of(&VALUE_SELECTORS)
        && (interp.is_value_branch(heap, class)?
            || interp.class_index_of_class(heap, class).ok()
                == interp.well_known_class(well_known_classes::OBJECT))
    {
        Some(
            "= and hash of a value are operations of the runtime: no class of the value branch \
             defines them, nor does Object",
        )
    } else {
        None
    })
}

/// The world stop of a change of a method dictionary ([`Interpreter::stop_world`]), entered with
/// what the change needs prepared. The wait for it is where another worker's change makes the
/// preparation stale; a debug build runs there what a test set ([`before_code_stops`]).
pub(super) fn code_stop<'h>(
    interp: &mut Interpreter,
    heap: &'h mut Heap,
    process: &mut Process,
) -> mt_heap::WorldStop<'h> {
    before_code_stop(interp, heap, process);
    interp.stop_world(heap, process)
}

/// Before every world stop of a change of code whose preparation another worker can make stale: what
/// a test set, in a debug build.
#[inline]
pub(crate) fn before_code_stop(interp: &mut Interpreter, heap: &mut Heap, process: &mut Process) {
    #[cfg(debug_assertions)]
    if let Some(mut change) = BEFORE_CODE_STOPS.take() {
        change(interp, heap, process);
        BEFORE_CODE_STOPS.set(Some(change));
    }
    let _ = (interp, heap, process);
}

/// What a test runs between a dictionary change's preparation and its world stop.
#[cfg(debug_assertions)]
pub type BeforeCodeStop = Box<dyn FnMut(&mut Interpreter, &mut Heap, &mut Process)>;

#[cfg(debug_assertions)]
thread_local! {
    static BEFORE_CODE_STOPS: std::cell::Cell<Option<BeforeCodeStop>> =
        const { std::cell::Cell::new(None) };
}

/// Debug builds, for the tests: has this thread run `change` — in place of another worker's —
/// after the preparation of an installation, a removal or a class update and before its world stop
/// ([`code_stop`]), at every one until it is set anew; `None` for nothing. A GC point, as the wait
/// for the stop is.
#[cfg(debug_assertions)]
#[doc(hidden)]
pub fn before_code_stops(change: Option<BeforeCodeStop>) {
    BEFORE_CODE_STOPS.set(change);
}

/// What the installation of one entry into a class's method dictionary needs of the heap,
/// allocated before the world stops ([`prepare_installation`]) and used inside the stop
/// ([`install_prepared`]): scratch indices, since the wait for the stop is a GC point.
pub(super) struct PreparedInstallation {
    /// A fresh dictionary, for a class that had none.
    dictionary: Option<usize>,
    /// The first of two larger arrays, `SELECTORS`' then `METHODS`', for a dictionary without room.
    arrays: Option<usize>,
}

/// Allocates what installing `selector` into the class or metaclass object `class` will need
/// (ADR-039 D; slice WS-M1): a dictionary where it has none, larger arrays where the selector is
/// new and the dictionary has no room for it, nothing otherwise. Pushed onto the interpreter's
/// scratch, which the caller truncates. A GC point.
pub(super) fn prepare_installation(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    class: Oop,
    selector: Oop,
) -> Result<PreparedInstallation, VmError> {
    let mut prepared = PreparedInstallation {
        dictionary: None,
        arrays: None,
    };
    match MethodDictionary::of_class(heap, class).map_err(malformed_dictionary)? {
        None => prepared.dictionary = Some(build_method_dictionary(interp, heap, process)?),
        Some(current) => {
            let found = current
                .probe(heap, selector)
                .map_err(malformed_dictionary)?
                .found;
            let size = current.size() + 1;
            if !found && !has_room(size, current.capacity()) {
                prepared.arrays = Some(interp.scratch.len());
                alloc_runtime_arrays(interp, heap, process, capacity_for(size))?;
            }
        }
    }
    Ok(prepared)
}

/// Installs `method` under `selector` in the class or metaclass object `class`, with the world
/// stopped (`heap` the stop's) and nothing allocated: `prepared`'s dictionary where the class has
/// none, its larger arrays where the dictionary has no room for a new entry. Answers whether it
/// did; `false`, with nothing written, where the preparation is stale — another worker changed the
/// dictionary before the stop — and the caller prepares again.
pub(super) fn install_prepared(
    interp: &Interpreter,
    heap: &Heap,
    class: Oop,
    selector: Oop,
    method: Oop,
    prepared: &PreparedInstallation,
) -> Result<bool, VmError> {
    let current = MethodDictionary::of_class(heap, class).map_err(malformed_dictionary)?;
    let mut dictionary = match (current, prepared.dictionary) {
        (Some(dictionary), _) => dictionary,
        (None, Some(at)) => {
            let fresh = interp.scratch[at];
            heap.set_slot(class, class_object::METHOD_DICTIONARY, fresh);
            MethodDictionary::read(heap, fresh).map_err(malformed_dictionary)?
        }
        (None, None) => return Ok(false),
    };
    let mut inserted = dictionary
        .insert(heap, selector, method)
        .map_err(malformed_dictionary)?;
    if inserted == Inserted::Full {
        // The entries into the prepared arrays, if they are large enough by now.
        let larger = prepared
            .arrays
            .map(|at| (interp.scratch[at], interp.scratch[at + 1]))
            .filter(|(selectors, _)| has_room(dictionary.size() + 1, heap.len(*selectors)));
        let Some((selectors, methods)) = larger else {
            return Ok(false);
        };
        inserted = dictionary
            .move_into(heap, selectors, methods)
            .and_then(|()| dictionary.insert(heap, selector, method))
            .map_err(malformed_dictionary)?;
    }
    match inserted {
        // ADR-039 C.2: the methods the method cache's size follows.
        Inserted::Added => interp.world.methods_added(1),
        // ADR-033 H.9 (the batch review's m4): the replaced method, if frozen, is the region's
        // garbage the ceiling's trigger estimates.
        Inserted::Replaced(replaced) => heap.note_code_replaced(replaced),
        Inserted::Full => return Ok(false),
    }
    Ok(true)
}

/// Methods that go into the dictionary of one class or metaclass in one world stop with other changes
/// (§28.3; slice WS-LY3): all of them or none, so the room for them is made before, and asked once
/// more in the stop. Everything by its place in the interpreter's scratch.
#[derive(Debug)]
pub(crate) struct MethodGroup {
    class: usize,
    methods: Vec<usize>,
    /// A dictionary for a class without one.
    dictionary: Option<usize>,
    /// The first of two larger arrays.
    arrays: Option<usize>,
}

impl MethodGroup {
    /// The method at `method` for the class or metaclass object at `class`.
    pub(crate) fn new(class: usize, method: usize) -> MethodGroup {
        MethodGroup {
            class,
            methods: vec![method],
            dictionary: None,
            arrays: None,
        }
    }

    /// One more.
    pub(crate) fn add(&mut self, method: usize) {
        self.methods.push(method);
    }

    /// The methods.
    pub(crate) fn methods<'a>(&'a self, interp: &'a Interpreter) -> impl Iterator<Item = Oop> + 'a {
        self.methods.iter().map(|&method| interp.scratch[method])
    }

    /// The class or metaclass object with the selector of each method.
    pub(crate) fn selectors<'a>(
        &'a self,
        interp: &'a Interpreter,
        heap: &'a Heap,
    ) -> impl Iterator<Item = (Oop, Oop)> + 'a {
        let class = interp.scratch[self.class];
        self.methods(interp)
            .map(move |method| (class, heap.slot(method, method::SELECTOR)))
    }

    /// The methods of the class that they replace.
    pub(crate) fn replaced(&self, interp: &Interpreter, heap: &Heap) -> Vec<Oop> {
        let class = interp.scratch[self.class];
        let Ok(Some(current)) = MethodDictionary::of_class(heap, class) else {
            return Vec::new();
        };
        let new: std::collections::HashSet<Oop> = self
            .selectors(interp, heap)
            .map(|(_, selector)| selector)
            .collect();
        let replaced = |(selector, method)| new.contains(&selector).then_some(method);
        current.entries(heap).filter_map(replaced).collect()
    }

    /// How many entries the class's dictionary has with them all, and how many it has slots for now.
    fn needs(&self, interp: &Interpreter, heap: &Heap) -> Result<(usize, usize), VmError> {
        let class = interp.scratch[self.class];
        let current = MethodDictionary::of_class(heap, class).map_err(malformed_dictionary)?;
        let mut new = std::collections::HashSet::new();
        for &method in &self.methods {
            let selector = rt_slot(heap, interp.scratch[method], method::SELECTOR)?;
            let found = match &current {
                Some(current) => {
                    current
                        .probe(heap, selector)
                        .map_err(malformed_dictionary)?
                        .found
                }
                None => false,
            };
            if !found {
                new.insert(selector);
            }
        }
        let (size, capacity) = current.map_or((0, 0), |c| (c.size(), c.capacity()));
        Ok((size + new.len(), capacity))
    }

    /// Makes the room. A GC point.
    pub(crate) fn prepare(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
    ) -> Result<(), VmError> {
        (self.dictionary, self.arrays) = (None, None);
        let (entries, mut capacity) = self.needs(interp, heap)?;
        if capacity == 0 {
            self.dictionary = Some(build_method_dictionary(interp, heap, process)?);
            capacity = MIN_CAPACITY;
        }
        if !has_room(entries, capacity) {
            self.arrays = Some(interp.scratch.len());
            alloc_runtime_arrays(interp, heap, process, capacity_for(entries))?;
        }
        Ok(())
    }

    /// Whether the room made is enough for the dictionary as it is in the stop.
    pub(crate) fn fits(&self, interp: &Interpreter, heap: &Heap) -> bool {
        self.needs(interp, heap).is_ok_and(|(entries, capacity)| {
            let larger = self.arrays.map(|at| heap.len(interp.scratch[at]));
            let fresh = self.dictionary.map(|_| MIN_CAPACITY);
            let room = [Some(capacity).filter(|&c| c > 0), fresh, larger];
            (capacity > 0 || self.dictionary.is_some())
                && room
                    .into_iter()
                    .flatten()
                    .any(|capacity| has_room(entries, capacity))
        })
    }

    /// Installs them all, with the world stopped and nothing allocated, and makes each a method of the class
    /// ([`Interpreter::disown`]). [`fits`](Self::fits) has said that it can't fail.
    pub(crate) fn install(&self, interp: &Interpreter, heap: &Heap) {
        const FITS: &str = "the dictionary was asked in this stop";
        let class = interp.scratch[self.class];
        let (entries, _) = self.needs(interp, heap).expect(FITS);
        let current = MethodDictionary::of_class(heap, class).expect(FITS);
        let mut dictionary = current.unwrap_or_else(|| {
            let fresh = interp.scratch[self.dictionary.expect(FITS)];
            heap.set_slot(class, class_object::METHOD_DICTIONARY, fresh);
            MethodDictionary::read(heap, fresh).expect(FITS)
        });
        if !has_room(entries, dictionary.capacity()) {
            let at = self.arrays.expect(FITS);
            let (selectors, methods) = (interp.scratch[at], interp.scratch[at + 1]);
            dictionary.move_into(heap, selectors, methods).expect(FITS);
        }
        for &method in &self.methods {
            let method = interp.scratch[method];
            heap.set_slot(method, method::CLASS, class);
            let selector = heap.slot(method, method::SELECTOR);
            match dictionary.insert(heap, selector, method).expect(FITS) {
                Inserted::Added => interp.world.methods_added(1),
                Inserted::Replaced(replaced) => heap.note_code_replaced(replaced),
                Inserted::Full => panic!("{FITS}"),
            }
        }
    }
}

/// A fresh, empty method dictionary (runtime-protected; its class is `Array` because the corpus
/// has no class for it), not yet installed: pushed onto the interpreter's scratch, answering its
/// index there (the caller installs it with the world stopped).
fn build_method_dictionary(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
) -> Result<usize, VmError> {
    let array_class = interp.require_class(well_known_classes::ARRAY)?;
    let dictionary = interp.alloc(
        heap,
        process,
        AllocRequest::pointers(array_class, method_dictionary::SLOT_COUNT).with_tag(Tag::RUNTIME),
    )?;
    let at = interp.scratch.len();
    interp.scratch.push(dictionary);
    for slot in [method_dictionary::SELECTORS, method_dictionary::METHODS] {
        let array = interp.alloc(
            heap,
            process,
            AllocRequest::pointers(array_class, MIN_CAPACITY).with_tag(Tag::RUNTIME),
        )?;
        rt_set_slot(heap, interp.scratch[at], slot, array)?;
    }
    rt_set_slot(heap, interp.scratch[at], method_dictionary::SIZE, small(0))?;
    Ok(at)
}

/// Two empty runtime-protected `Array`s of `capacity` slots pushed onto the interpreter's
/// scratch (the selector and method arrays a dictionary grows into, or shrinks into).
fn alloc_runtime_arrays(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    capacity: usize,
) -> Result<(), VmError> {
    let array_class = interp.require_class(well_known_classes::ARRAY)?;
    for _ in 0..2 {
        let array = interp.alloc(
            heap,
            process,
            AllocRequest::pointers(array_class, capacity).with_tag(Tag::RUNTIME),
        )?;
        interp.scratch.push(array);
    }
    Ok(())
}

/// `Behavior >> removeSelector:` with the epoch bump, at the code-modification boundary (the
/// dictionary is read and rewritten with the world stopped, ADR-015 H7): the entries after the
/// removed one shift back (ADR-039 B; slice WS-M1). A removal that leaves fewer than a quarter of
/// the slots taken moves the entries into smaller arrays, allocated before the stop; where the
/// heap refuses them, or another worker changed the dictionary meanwhile, it keeps the arrays it
/// has — a removal never fails for memory.
pub fn behavior_remove_selector(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    // §16.8.2 (`crate::progress`): a change of code that keeps discarding a transaction waits.
    if let Some(waits) = interp.code_change_waits(process) {
        return Ok(waits);
    }
    // ADR-035 K.2 (slice WS-MV1, the review's M1): a private primitive method changes code
    // only in the load step or for an announcing caller; elsewhere its body announces.
    if !super::code_change_permitted(interp, heap, process, call) {
        return Ok(PrimResult::Fail);
    }
    let class = call.receiver(process);
    // Slice WS-K33: as `behavior_install_method`, a recorded class or metaclass only.
    if !interp.is_recorded_behavior(heap, class) {
        return Ok(PrimResult::Fail);
    }
    let mark = interp.scratch.len();
    let smaller = prepare_shrinking(interp, heap, process, class)?;
    let stop = code_stop(interp, heap, process);
    let class = call.receiver(process);
    let selector = interp.name_to_compare(&stop, call.arg(process, 0));
    let removed = remove_prepared(interp, &stop, class, selector, smaller)?;
    if removed {
        interp.bump_code_epoch();
    }
    drop(stop);
    interp.scratch.truncate(mark);
    if removed {
        ret(call.receiver(process))
    } else {
        Ok(PrimResult::Fail)
    }
}

/// Allocates the smaller arrays the removal of one entry from `class`'s dictionary will move the
/// others into, where it leaves fewer than a quarter of the slots taken (`shrunk_capacity`):
/// the scratch index of the first, `None` where the arrays stay. A GC point.
fn prepare_shrinking(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    class: Oop,
) -> Result<Option<usize>, VmError> {
    let current = MethodDictionary::of_class(heap, class).map_err(malformed_dictionary)?;
    let Some(capacity) =
        current.and_then(|d| shrunk_capacity(d.size().saturating_sub(1), d.capacity()))
    else {
        return Ok(None);
    };
    let at = interp.scratch.len();
    match alloc_runtime_arrays(interp, heap, process, capacity) {
        Ok(()) => Ok(Some(at)),
        Err(VmError::Allocation(_) | VmError::AllocFault(_)) => {
            interp.scratch.truncate(at);
            Ok(None)
        }
        Err(e) => Err(e),
    }
}

/// Removes `selector` from the dictionary of the class or metaclass object `class`, with the world
/// stopped (`heap` the stop's) and nothing allocated, and moves the entries left into the arrays
/// [`prepare_shrinking`] prepared at `smaller` where they are what the dictionary now shrinks to.
/// Answers whether `class` had the selector.
fn remove_prepared(
    interp: &Interpreter,
    heap: &Heap,
    class: Oop,
    selector: Oop,
    smaller: Option<usize>,
) -> Result<bool, VmError> {
    let current = MethodDictionary::of_class(heap, class).map_err(malformed_dictionary)?;
    let Some(mut dictionary) = current else {
        return Ok(false);
    };
    let Some(removed) = dictionary
        .remove(heap, selector)
        .map_err(malformed_dictionary)?
    else {
        return Ok(false);
    };
    // ADR-033 H.9 (the batch review's m4): the removed method, if frozen, is the region's garbage
    // the ceiling's trigger estimates.
    heap.note_code_replaced(removed);
    interp.world.method_removed();
    if let Some(at) = smaller {
        let (selectors, methods) = (interp.scratch[at], interp.scratch[at + 1]);
        if shrunk_capacity(dictionary.size(), dictionary.capacity()) == Some(heap.len(selectors)) {
            dictionary
                .move_into(heap, selectors, methods)
                .map_err(malformed_dictionary)?;
        }
    }
    Ok(true)
}

/// `Behavior >> isAbstract`: `Object`, the branch roots, `#kind : #abstract` classes (a recorded
/// behavior only, slice WS-K34) — since slice tessera-hood-standin the third root `RemoteObject`
/// and the stand-ins' protocol `RemoteStandIn` too (ADR-T01 B.1, D.2; well-known classes 80–81),
/// which `basicNew` refuses.
pub fn behavior_is_abstract(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let class = recorded_receiver_or_fail!(interp, heap, process, call);
    let index = interp.class_index_of_class(heap, class).ok();
    let is_abstract = class_kind(heap, class)? == class_object::KIND_ABSTRACT
        || index.is_some_and(|index| is_remote_root(interp, index))
        || index.is_some()
            && ["Object", "IdentityObject", global_names::VALUE_OBJECT]
                .into_iter()
                .any(|root| index == interp.global_class(heap, root));
    ret(interp.boolean(is_abstract))
}

/// `ClassDescription >> category` (a recorded behavior only, slice WS-K34).
pub fn behavior_category(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let class = recorded_receiver_or_fail!(interp, heap, process, call);
    ret(rt_slot(heap, class, class_object::CATEGORY)?)
}

/// `ClassDescription >> package`: the package Symbol of the class's source directory, or
/// `nil` for a class declared at run time (`valueClassDeclare`), which belongs to no package. A
/// recorded behavior only (slice WS-K34).
pub fn behavior_package(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let class = recorded_receiver_or_fail!(interp, heap, process, call);
    ret(rt_slot(heap, class, class_object::PACKAGE)?)
}

/// `ExceptionEscapeSchema class >> for: anExceptionClass` (§19.11.2): the
/// `ExceptionEscapeSchema` instance the image builder placed in the argument class's
/// `DESCRIPTOR` slot, or `nil` when the argument is not a class object or that class
/// established no schema of its own (schemas are not inherited; a value class's slot holds its
/// value descriptor, which is not answered here). The argument a recorded class and the receiver
/// a recorded behavior (slice WS-K34; formerly any runtime-protected object of sixteen slots and
/// any receiver).
pub fn escape_schema_for(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let class = call.arg(process, 0);
    if !interp.is_recorded_behavior(heap, class)
        || !interp.is_recorded_behavior(heap, call.receiver(process))
    {
        return Ok(PrimResult::Fail);
    }
    let descriptor = rt_slot(heap, class, class_object::DESCRIPTOR)?;
    if descriptor.is_null() || descriptor == interp.nil {
        return ret(interp.nil);
    }
    let schema_class = interp.class_index_of_class(heap, call.receiver(process))?;
    if heap.class_index_of(descriptor) != Some(schema_class) {
        return ret(interp.nil);
    }
    ret(descriptor)
}

/// `ExportProjection class >> for: aClass` (ADR-016 §3): the `ExportProjection` the argument
/// class established — the one the image builder lowered from its header's `#exportProjection`,
/// or the built-in one of a kernel collection or stream — held in its class object's
/// `EXPORT_PROJECTION` slot; `nil` when the class established none (a projection is not
/// inherited in the slot: `ExportProjection class >> describing:` walks the superclasses) or its
/// class object predates the slot. Fails for anything but a recorded class (slice WS-K34).
pub fn export_projection_for(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let class = call.arg(process, 0);
    if !interp.is_class_object(heap, class) || !interp.is_recorded_behavior(heap, class) {
        return Ok(PrimResult::Fail);
    }
    if heap.len(class) <= class_object::EXPORT_PROJECTION {
        return ret(interp.nil);
    }
    let projection = rt_slot(heap, class, class_object::EXPORT_PROJECTION)?;
    if projection.is_reference()
        && heap.class_index_of(projection)
            == interp.well_known_class(well_known_classes::EXPORT_PROJECTION)
    {
        return ret(projection);
    }
    ret(interp.nil)
}

/// `RuntimeDiagnostics class >> isReferenceFree: anObject` (§31 diagnostics; ADR-016 §2):
/// whether anObject is reference-free — an immediate, `nil`, or a completed value whose
/// reference-free mark (FORMAT bit 14) completion set. An implementation observation for tests;
/// no application primitive answers the mark, and equality, hashing and reflection never read
/// it.
pub fn value_is_reference_free(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let value = call.arg(process, 0);
    ret(interp.boolean(heap.keeps_reference_free(value)))
}

/// `ClassDescription >> comment` (`''` when none; a recorded behavior only, slice WS-K34).
pub fn behavior_comment(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let class = recorded_receiver_or_fail!(interp, heap, process, call);
    let comment = rt_slot(heap, class, class_object::COMMENT)?;
    if comment.is_null() || comment == interp.nil {
        return ret(interp.new_string(heap, process, "")?);
    }
    ret(comment)
}

/// `Class >> classVariableNames`. A recorded behavior only (slice WS-K34, M3): a forged one's
/// `CLASS_VARIABLES` named the objects whose first slot the copy read as a binding's key.
pub fn class_variable_names(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let class = recorded_receiver_or_fail!(interp, heap, process, call);
    let bindings = rt_slot(heap, class, class_object::CLASS_VARIABLES)?;
    if bindings.is_null() || bindings == interp.nil {
        return ret(interp.new_array(heap, process, 0)?);
    }
    let len = heap.len(bindings);
    let names = interp.new_array(heap, process, len)?;
    let bindings = rt_slot(heap, call.receiver(process), class_object::CLASS_VARIABLES)?;
    for i in 0..len {
        let binding = rt_slot(heap, bindings, i)?;
        let key = rt_slot(heap, binding, global_binding::KEY)?;
        rt_set_slot(heap, names, i, key)?;
    }
    ret(names)
}

/// The class side's declarations record of `class` (ADR-014 §2; ADR-021 F.1, runtime layout
/// version 8): `Some` of the record — slot `class_object::CLASS_SIDE_DECLARATIONS` of the
/// class's metaclass, an Array of `{ name. form }` pairs — or of `nil` for a metaclass without
/// one; `None` when `class` is not an instance-side class object whose class is a metaclass.
fn class_side_record(
    interp: &Interpreter,
    heap: &Heap,
    class: Oop,
) -> Result<Option<Oop>, VmError> {
    // Slice WS-K34: a recorded class (formerly any runtime-protected object of sixteen slots).
    if !interp.is_recorded_behavior(heap, class)
        || rt_slot(heap, class, class_object::THIS_CLASS)? != interp.nil
    {
        return Ok(None);
    }
    let metaclass = interp.class_of(heap, class)?;
    if !interp.is_instance_of_well_known(heap, metaclass, well_known_classes::METACLASS) {
        return Ok(None);
    }
    let record = rt_slot(heap, metaclass, class_object::CLASS_SIDE_DECLARATIONS)?;
    let is_record =
        record.is_reference() && record != interp.nil && heap.format(record) == Format::Pointers;
    Ok(Some(if is_record { record } else { interp.nil }))
}

/// `Class >> classSideDeclarations` (ADR-021 F.1, B.1, B.4; ADR-014 §2; slice WS-B6.3): the
/// class side's declarations record read back into fresh Arrays — one `{ name. form }` Array per
/// entry, in the record's order, holding the record's own Symbols: the name, and the form `#var`,
/// `#local`, `#dynamic` or `#once` (a constant has no entry) —, an empty Array for a class whose
/// metaclass has no record. The in-image compiler reads a class-side name's form from it as
/// `mt_boot::live::class_context` reads the record (`ScopeAnalyser`), and the browser's header
/// renders the form markers from it (`ToolSession >> definitionOf:`). An immutable read: the
/// record is runtime-protected until the class side is sealed and read-only afterwards, and only
/// code modification replaces it. Fails for a receiver that is not an instance-side class object,
/// and when the record is replaced between the reads (a `classUpdate` under a world stop while
/// this primitive allocates).
pub fn class_side_declarations(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(record) = class_side_record(interp, heap, call.receiver(process))? else {
        return Ok(PrimResult::Fail);
    };
    let count = if record == interp.nil {
        0
    } else {
        heap.len(record)
    };
    let (result, rule) = interp.new_array_to_fill(heap, process, count)?;
    let mark = interp.scratch.len();
    interp.scratch.push(result);
    for i in 0..count {
        let pair = match interp.new_array(heap, process, 2) {
            Ok(pair) => pair,
            Err(e) => {
                interp.scratch.truncate(mark);
                return Err(e);
            }
        };
        // Read after the allocation, which may have moved the record (a collection).
        let record = match class_side_record(interp, heap, call.receiver(process)) {
            Ok(Some(record)) if record != interp.nil && heap.len(record) == count => record,
            Ok(_) => {
                interp.scratch.truncate(mark);
                return Ok(PrimResult::Fail);
            }
            Err(e) => {
                interp.scratch.truncate(mark);
                return Err(e);
            }
        };
        let entry = rt_slot(heap, record, i)?;
        let (name, form) = if entry.is_reference()
            && heap.format(entry) == Format::Pointers
            && heap.len(entry) == 2
        {
            (rt_slot(heap, entry, 0)?, rt_slot(heap, entry, 1)?)
        } else {
            (interp.nil, interp.nil)
        };
        let result = interp.scratch[mark];
        let filled = interp
            .fill_slot(heap, rule, pair, 0, name)
            .and_then(|()| interp.fill_slot(heap, rule, pair, 1, form))
            .and_then(|()| interp.fill_slot(heap, rule, result, i, pair));
        if let Err(e) = filled {
            interp.scratch.truncate(mark);
            return Err(e);
        }
    }
    let result = interp.scratch[mark];
    interp.scratch.truncate(mark);
    ret(result)
}

/// `Metaclass >> soleInstance` (a recorded behavior only, slice WS-K34).
pub fn metaclass_sole_instance(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let class = recorded_receiver_or_fail!(interp, heap, process, call);
    ret(rt_slot(heap, class, class_object::THIS_CLASS)?)
}

/// `ValueObject >> complete` (§1.9.1). Completion reads the construction storage's fields and
/// rewrites its header (COMPLETED, the semantic hash, the value tag), so it writes the storage
/// and needs Write authority over it. Another principal's storage, reached through a retained
/// alias, fails with `OwnershipError` before a field is read, and the storage stays
/// construction storage (§4.1, §4.11.4; ADR-002). Without the check, completion would also
/// relabel the foreign storage as a value that every execution may read.
pub fn value_complete(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    // Again from the start where a loan has begun, or another process has completed the value, just
    // before the stop below: every further round takes one more of either.
    loop {
        if let Some(out) = complete_unless_changed(interp, heap, process, call)? {
            return Ok(out);
        }
    }
}

/// [`value_complete`], or `None` with nothing done where what its questions found holds no longer in the
/// stop of the world that the completion takes.
fn complete_unless_changed(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<Option<PrimResult>, VmError> {
    let receiver = call.receiver(process);
    if receiver.is_immediate() || is_completed_value(heap, receiver) {
        return ret(receiver).map(Some);
    }
    if !receiver.is_reference() || heap.branch(receiver) != Branch::Value {
        return Ok(Some(PrimResult::Fail));
    }
    // Completion relabels the storage as a value: a layout change no grant over it permits
    // (ADR-018 C.8, §4.13.4) — BorrowConflict for whoever may touch it — except the holder of
    // the allocation lease whose fresh storage it is (§4.21.4: the lease does not change
    // value-construction semantics; WS-A8).
    let own_fresh = interp.authority.read().completes_in_own_fresh_storage(
        &process.authority,
        heap.tag(receiver),
        receiver,
        heap.ident_hash(receiver),
    );
    if !own_fresh
        && let Some(out) =
            super::ownership::lent_storage_conflict(interp, heap, process, call, receiver)
    {
        return Ok(Some(out));
    }
    if let Err(f) = crate::local_grants::resolve_object_of(
        interp,
        heap,
        process,
        receiver,
        mt_authority::Access::Write,
    ) {
        return Ok(Some(fault(interp, heap, process, call, f)));
    }
    // Construction storage in a shared region of ordinary objects — which the kernel's protocols
    // never make: a value class's instances are allocated in the home region under a shared
    // selection (`Interpreter::instance_target`) and `ValueObject >> shallowCopy` answers the
    // receiver, so only the `shallowCopy` primitive sent past that override could — may be
    // written by any holder of a reference while the completion reads its fields and rewrites its
    // header (ADR-019 J.3). Defensively, outside an attempt it completes with the world stopped,
    // where no other process is between an access's check and its store. Inside an attempt only
    // the attempt's own construction storage gets here (`value_complete_in_attempt`), which no
    // other process can reach (J.7). Region 0's — the boot process's values under construction —
    // completes as before.
    if process.txn.is_none()
        && interp.authority.has_shared_regions()
        && interp
            .authority
            .read()
            .shared_region_of_tag(heap.tag(receiver))
            .is_some()
    {
        let mut stop = interp.stop_world(heap, process);
        // The stop was a GC point, and another process's stop may have come first, in which a loan began
        // (ADR-018's amendment "what a verdict rests on once the lock is released", point 2): the
        // receiver read again, and everything asked again.
        let receiver = call.receiver(process);
        let (tag, hash) = (stop.tag(receiver), stop.ident_hash(receiver));
        let lent = {
            let tables = interp.authority.read();
            let every = (0, u32::MAX);
            !tables.completes_in_own_fresh_storage(&process.authority, tag, receiver, hash)
                && tables.slots_lent_by(tag, receiver, hash, every, Some(&process.authority))
                    != mt_authority::Lent::No
        };
        if lent
            || is_completed_value(&stop, receiver)
            || crate::local_grants::resolve_again(
                interp,
                &stop,
                process,
                receiver,
                mt_authority::Access::Write,
            )
            .is_err()
        {
            return Ok(None);
        }
        let result = if stop.format(receiver).holds_oops() {
            interp.values.complete(&mut stop, receiver)
        } else {
            interp.values.complete_bytes(&mut stop, receiver)
        };
        drop(stop);
        return match result {
            Ok(()) => ret(call.receiver(process)).map(Some),
            Err(_) => Ok(Some(PrimResult::Fail)),
        };
    }
    let result = if heap.format(receiver).holds_oops() {
        interp.values.complete(heap, receiver)
    } else {
        interp.values.complete_bytes(heap, receiver)
    };
    match result {
        Ok(()) => ret(receiver).map(Some),
        Err(_) => Ok(Some(PrimResult::Fail)),
    }
}

/// The text of the refusal of [`value_complete_in_attempt`] (ADR-019 C.11):
/// `TransactionEffectError` before effect.
pub const COMPLETION_OF_OLDER_STORAGE: &str = "completing construction storage older than the transaction's attempt: completion rewrites the object's header, which no rollback restores";

/// `ValueObject >> complete` inside a transaction's attempt (ADR-019 C.8, C.11, J.7; §1.9.1,
/// §16.1): completion rewrites the storage's header — COMPLETED, the semantic hash, the value tag
/// — which no undo entry restores (C.2 logs slots and units), so inside an attempt only
/// construction storage the attempt allocated itself completes, in place, as value construction
/// does (J.7; a discard takes the value away). Older construction storage is refused before effect
/// with `TransactionEffectError`: an abort would leave it completed, a change of application state
/// by a discarded attempt (§16.1). Inside an `atomicNested:` layer "the attempt" is the innermost
/// layer (ADR-020 B.2; WS-T3.1, `Attempt::owns_innermost`): construction storage the attempt or an
/// enclosing layer allocated is older storage for the layer, whose discard could not undo its
/// completion (§20.4). A completed value and an immediate answer themselves as outside; everything
/// else is [`value_complete`]'s.
pub fn value_complete_in_attempt(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let receiver = call.receiver(process);
    if receiver.is_reference()
        && heap.branch(receiver) == Branch::Value
        && !heap.is_completed(receiver)
        && let Some(attempt) = process.attempt.as_deref_mut()
        && !attempt.owns_innermost(heap, receiver)
    {
        return Ok(fault(
            interp,
            heap,
            process,
            call,
            AccessFault::TransactionEffect(COMPLETION_OF_OLDER_STORAGE),
        ));
    }
    value_complete(interp, heap, process, call)
}

/// `ValueObject class >> valueDescriptor` (a recorded behavior only, slice WS-K34): the descriptor
/// of a concrete value class, `nil` for every other class, whose `DESCRIPTOR` slot may hold
/// something else ([`class_object::DESCRIPTOR`]).
pub fn value_descriptor(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let class = recorded_receiver_or_fail!(interp, heap, process, call);
    if class_kind(heap, class)? != class_object::KIND_VALUE {
        return ret(interp.nil);
    }
    ret(rt_slot(heap, class, class_object::DESCRIPTOR)?)
}

/// `Behavior class >> fieldConstraintsOf: aClass` (§1.9.2; ADR-004's amendment of 2026-12-25): the
/// constraints of a value class's representation fields, the read-only Array parallel to its
/// instance layout that a concrete class's descriptor has and an abstract class's `DESCRIPTOR` slot
/// holds; `nil` for a class that records none — an abstract one without a constrained field, an
/// identity class. Read without a message to the argument, a class the class table records.
pub fn behavior_field_constraints_of(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let class = match recorded_argument(interp, heap, process, call) {
        Some(class) if interp.is_class_object(heap, class) => class,
        _ => return Ok(PrimResult::Fail),
    };
    let record = rt_slot(heap, class, class_object::DESCRIPTOR)?;
    match class_kind(heap, class)? {
        class_object::KIND_VALUE if record != interp.nil => ret(rt_slot(
            heap,
            record,
            mt_values::layout::value_descriptor::CONSTRAINTS,
        )?),
        class_object::KIND_ABSTRACT => ret(record),
        _ => ret(interp.nil),
    }
}

/// `ValueObject >> isCompleted`.
pub fn value_is_completed(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let receiver = call.receiver(process);
    ret(interp.boolean(
        receiver.is_immediate() || (receiver.is_reference() && heap.is_completed(receiver)),
    ))
}

/// `ValueObject class >> fromFields:` (§1.9): construction storage filled from `anArray` in
/// field order — for `LiteralArray` its elements, as many as the Array has (§1.11) —, then
/// completed; one acceptance (a rejected completion fails into
/// `ValueConstructionError`). The receiver a recorded class (slice WS-K34: a forged one's
/// `CLASS_INDEX` and `KIND` named the class to construct).
pub fn value_from_fields(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let (class, fields) = (call.receiver(process), call.arg(process, 0));
    if !interp.is_recorded_behavior(heap, class) {
        return Ok(PrimResult::Fail);
    }
    let Ok(index) = interp.class_index_of_class(heap, class) else {
        return Ok(PrimResult::Fail);
    };
    // §28.2: no instance is made from fields where the runtime alone completes them, or makes them.
    if let Some(refused) = interp.refuse_raw(heap, process, call, index, RawOperation::Instance) {
        return refused;
    }
    if class_kind(heap, class)? != class_object::KIND_VALUE || !interp.is_array(heap, fields) {
        return Ok(PrimResult::Fail);
    }
    // D190 (2): a completed `UndefinedObject`, `True` or `False` other than nil, true and false
    // would be identical to it by representation (§1.1) and yet another word.
    if interp.is_singleton_class(index) {
        return Ok(PrimResult::Fail);
    }
    let Some(record) = heap.classes().get(index) else {
        return Ok(PrimResult::Fail);
    };
    // An array literal has as many elements as it is given (§1.11; ADR-042 B); completion checks
    // each of them.
    let is_literal = interp.well_known_class(well_known_classes::LITERAL_ARRAY) == Some(index);
    let expected = if is_literal {
        interp.logical_len(heap, fields)
    } else {
        interp
            .numeric_values(heap)
            .and_then(|v| v.describe_class(heap, index))
            .map_or(record.instance_size as usize, |d| d.field_names.len())
    };
    if record.format != Format::Pointers || interp.logical_len(heap, fields) != expected {
        return Ok(PrimResult::Fail);
    }
    // The fields are read through the barrier with the caller's authority before anything is
    // allocated (the A4.7 review); the copy after the allocation (a GC point) asks for them and
    // reads them again the same way, since another process may have lent the Array meanwhile, where
    // it lies in a shared region.
    if let Err(f) = read_arguments(interp, heap, process, fields, expected) {
        return Ok(fault(interp, heap, process, call, f));
    }
    // Completed at once: a value, never fresh storage (ADR-018 C.2, C.3).
    let indexed = if is_literal { expected } else { 0 };
    let object = interp.alloc_runtime_instance(heap, process, index, indexed)?;
    // The allocation was a GC point: the fields are read again, through the barrier in the
    // process's mode as before (ADR-019 C.11: a region-0 Array's elements are shared locations),
    // which allocates nothing; the object is the attempt's own inside one, so the fill is the
    // trusted store.
    let fields = call.arg(process, 0);
    let values = match read_arguments(interp, heap, process, fields, expected) {
        Ok(values) => values,
        Err(f) => return Ok(fault(interp, heap, process, call, f)),
    };
    for (i, v) in values.into_iter().enumerate() {
        rt_set_slot(heap, object, i, v)?;
    }
    match interp.values.complete(heap, object) {
        Ok(()) => ret(object),
        Err(_) => Ok(PrimResult::Fail),
    }
}

/// How deep the host reads a declaration's arguments ([`value_class_declare`]): a projection
/// Dictionary (step 0), its `array` (1), an Association `#fields -> …` (2), the field
/// Dictionary (3), its `array` (4), an Association `#label -> #immutableText` (5) and its
/// Symbols (6).
const DECLARATION_DEPTH: usize = 6;

/// `ValueClass class >> named:fields:equalityKey:constraints:` and
/// `named:fields:equalityKey:constraints:exportProjection:` (§1.7; ADR-016 §3, by arity): the
/// host creates the class and establishes its projection, if any (it needs the image builder),
/// then the primitive publishes it as a code modification ([`publish_new_class`]); the argument
/// kinds are validated first, and the primitive fails into `InvalidDeclaration` when the host
/// declines — a projection that is not complete and sound creates nothing. The host reads the
/// declaration's Arrays, Dictionaries, Associations and Symbols without an authority context,
/// so the primitive authorizes the whole argument graph first ([`super::authorize_graph_read`]
/// to [`DECLARATION_DEPTH`]): storage the process may not read fails with `OwnershipError`
/// before the host runs (§4.1, ADR-002).
pub fn value_class_declare(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    // §16.8.2 (`crate::progress`): a change of code that keeps discarding a transaction waits.
    if let Some(waits) = interp.code_change_waits(process) {
        return Ok(waits);
    }
    // ADR-035 K.2 (slice WS-MV1, the review's M1): a private primitive method changes code
    // only in the load step or for an announcing caller; elsewhere its body announces.
    if !super::code_change_permitted(interp, heap, process, call) {
        return Ok(PrimResult::Fail);
    }
    let (name, fields, key, constraints) = (
        call.arg(process, 0),
        call.arg(process, 1),
        call.arg(process, 2),
        call.arg(process, 3),
    );
    let projection = if call.arity > 4 {
        call.arg(process, 4)
    } else {
        interp.nil
    };
    if !interp.is_instance_of_well_known(heap, name, well_known_classes::SYMBOL)
        || !interp.is_array(heap, fields)
        || process.txn.is_some()
    {
        return Ok(PrimResult::Fail);
    }
    if let Some(refused) = super::authorize_reads(
        interp,
        heap,
        process,
        call,
        &[name, fields, key, constraints, projection],
        DECLARATION_DEPTH,
    ) {
        return Ok(refused);
    }
    let superclass = interp
        .global_class_object(heap, global_names::VALUE_OBJECT)
        .unwrap_or(interp.nil);
    let result = super::system::with_host(interp, heap, process, |host, heap, roots| {
        host.define_value_class(
            heap,
            roots,
            name,
            superclass,
            fields,
            key,
            constraints,
            projection,
        )
    });
    match result {
        Ok(class) => ret(publish_new_class(interp, heap, process, class)?),
        Err(_) => Ok(PrimResult::Fail),
    }
}

/// Publishes a class and its metaclass created at run time (`valueClassDeclare`) as a **code
/// modification** (§28.3; ADR-015 H7), like `addSelector:withMethod:` and `Smalltalk at:put:`:
/// the superclass's and the superclass's metaclass's `SUBCLASSES` gain the new class and
/// metaclass, and the `CLASS_TABLE` special array records both at their class indices. Every
/// worker reads these arrays (`Behavior >> subclasses`, `allSubclasses`, the test runner, the
/// class browser), so they change only with the world stopped: an Array that must grow — a full
/// `SUBCLASSES` Array, which grows by doubling ([`crate::subclasses`], slice WS-K81), or the class
/// table — is allocated first, then with the world stopped the current arrays are re-read, an
/// entry appended in place where an Array has room and otherwise the entries copied into the
/// prepared Array with the new one and that Array published, and the code-modification epoch
/// advances before the stop is released, which every worker acquires before its next step. Two
/// definitions on two workers are serialised by their stops, so neither loses the other's entry;
/// a preparation another definition made stale meanwhile (an Array filled, a table grown) is made
/// again, nothing changed. Answers the class.
pub(crate) fn publish_new_class(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    class: Oop,
) -> Result<Oop, VmError> {
    let mark = interp.scratch.len();
    interp.scratch.push(class);
    let array_class = interp.require_class(well_known_classes::ARRAY)?;
    let runtime_array =
        |len: usize| AllocRequest::pointers(array_class, len).with_tag(Tag::RUNTIME);
    loop {
        // 1. The preparation, outside the stop (allocation is a GC point: oops are re-read): a
        // larger SUBCLASSES Array for each side that is full, `nil` for one with room.
        for side in [Side::Class, Side::Metaclass] {
            let lengths = new_class_lengths(interp, heap, interp.scratch[mark])?;
            let prepared = match crate::subclasses::growth(heap, lengths.owner(side))? {
                Some(capacity) => interp.alloc(heap, process, runtime_array(capacity))?,
                None => interp.nil,
            };
            interp.scratch.push(prepared);
        }
        let lengths = new_class_lengths(interp, heap, interp.scratch[mark])?;
        let table = if lengths.table < lengths.needed {
            interp.alloc(
                heap,
                process,
                runtime_array(lengths.needed.max(lengths.table * 2)),
            )?
        } else {
            interp.nil
        };
        interp.scratch.push(table);
        // 2. The change, with the world stopped and nothing allocated: every append decided
        // before the first store.
        let mut stop = interp.stop_world(heap, process);
        let class = interp.scratch[mark];
        let now = new_class_lengths(interp, &stop, class)?;
        let table = interp.scratch[mark + 3];
        let prepared = |k: usize| Some(interp.scratch[mark + k]).filter(|p| *p != interp.nil);
        let appends = (
            crate::subclasses::plan(&stop, now.superclass, prepared(1))?,
            crate::subclasses::plan(&stop, now.super_meta, prepared(2))?,
        );
        let table_fits =
            now.table >= now.needed || (table != interp.nil && stop.len(table) >= now.needed);
        let ((Some(class_append), Some(meta_append)), true) = (appends, table_fits) else {
            // Another worker changed an array meanwhile: prepare again.
            drop(stop);
            interp.scratch.truncate(mark + 1);
            continue;
        };
        let metaclass = interp.class_of(&stop, class)?;
        crate::subclasses::apply(&mut stop, now.superclass, class, class_append);
        crate::subclasses::apply(&mut stop, now.super_meta, metaclass, meta_append);
        let root = stop.image_root();
        let mut class_table = stop.slot(root, special_objects::CLASS_TABLE);
        if now.table < now.needed {
            for i in 0..now.table {
                let value = stop.slot(class_table, i);
                stop.set_slot(table, i, value);
            }
            stop.set_slot(root, special_objects::CLASS_TABLE, table);
            class_table = table;
        }
        stop.set_slot(class_table, now.class_index, class);
        stop.set_slot(class_table, now.meta_index, metaclass);
        interp.bump_code_epoch();
        drop(stop);
        let class = interp.scratch[mark];
        interp.scratch.truncate(mark);
        return Ok(class);
    }
}

/// The side of a publication: the class, linked under its superclass, or its metaclass, linked
/// under the superclass's metaclass.
#[derive(Clone, Copy, Debug)]
pub(super) enum Side {
    Class,
    Metaclass,
}

/// What [`publish_new_class`] reads before and after its preparation.
pub(super) struct NewClassLengths {
    pub(super) superclass: Oop,
    pub(super) super_meta: Oop,
    pub(super) table: usize,
    pub(super) needed: usize,
    pub(super) class_index: usize,
    pub(super) meta_index: usize,
}

impl NewClassLengths {
    /// The class whose `SUBCLASSES` the side's entry goes into.
    pub(super) fn owner(&self, side: Side) -> Oop {
        match side {
            Side::Class => self.superclass,
            Side::Metaclass => self.super_meta,
        }
    }
}

pub(super) fn new_class_lengths(
    interp: &Interpreter,
    heap: &Heap,
    class: Oop,
) -> Result<NewClassLengths, VmError> {
    let metaclass = interp.class_of(heap, class)?;
    let superclass = rt_slot(heap, class, class_object::SUPERCLASS)?;
    let super_meta = rt_slot(heap, metaclass, class_object::SUPERCLASS)?;
    let len_of = |array: Oop| {
        if array.is_reference() && array != interp.nil {
            heap.len(array)
        } else {
            0
        }
    };
    let class_index = interp.class_index_of_class(heap, class)?.get() as usize;
    let meta_index = interp.class_index_of_class(heap, metaclass)?.get() as usize;
    Ok(NewClassLengths {
        superclass,
        super_meta,
        table: len_of(heap.slot(heap.image_root(), special_objects::CLASS_TABLE)),
        needed: class_index.max(meta_index) + 1,
        class_index,
        meta_index,
    })
}

/// `RuntimeDiagnostics class >> classTableIncludes: aClass` (§31 diagnostics; ADR-011 A.2, the
/// M2 exit): whether the `CLASS_TABLE` special array — the table the test runner and the image
/// tools enumerate — holds `aClass` at its class index and its metaclass at the metaclass's
/// index. A run-time value class is entered there by its code modification
/// ([`publish_new_class`]); the concurrency tests check that no definition lost another's
/// entry. Fails for anything but a class.
pub fn class_table_includes(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let class = call.arg(process, 0);
    if !interp.is_class_object(heap, class) {
        return Ok(PrimResult::Fail);
    }
    let metaclass = interp.class_of(heap, class)?;
    let table = heap.slot(heap.image_root(), special_objects::CLASS_TABLE);
    let holds = |object: Oop| -> Result<bool, VmError> {
        let index = interp.class_index_of_class(heap, object)?.get() as usize;
        Ok(table.is_reference() && index < heap.len(table) && heap.slot(table, index) == object)
    };
    let answer = holds(class)? && holds(metaclass)?;
    ret(interp.boolean(answer))
}

/// `Behavior class >> methodsHoldingBindingsNamed: aSymbol` (slice WS-K43's review; ADR-021 B.2,
/// C.6; §28.6.6): every method of every class and metaclass the class table records whose literal
/// frame, or a nested block's, holds a binding of the key `aSymbol`, a global's or a class
/// variable's — an `Array` of [`global_binding::SLOT_COUNT`] slots, what `Smalltalk bindingAt:`
/// and `Class >> classVariableBindingAt:` answer: tagged [`Tag::IMMUTABLE`] once sealed, bound or
/// left by a removal, and a cell of region 0 for a class variable declared `var`, which is never
/// sealed (ADR-014 decision 2) —, as a flat `Array` of `behavior, selector, binding` triples. A
/// literal array is none: it is a `LiteralArray`.
/// A behavior whose class is not linked ([`is_linked_class`]: an abandoned definition's, a
/// definition's not bound yet) is never answered. The walk allocates nothing, so no safepoint comes
/// in it and no publication completes meanwhile: every method dictionary is read in one published
/// version, as `behaviorMethodDictionary`'s snapshot is. It answers what the tools' references walk found in
/// Smalltalk over a copy of every method dictionary and literal frame, without the copies.
pub fn methods_holding_bindings_named(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let key = call.arg(process, 0);
    if !interp.is_instance_of_well_known(heap, key, well_known_classes::SYMBOL) {
        return Ok(PrimResult::Fail);
    }
    let mark = interp.scratch.len();
    let table = heap.slot(heap.image_root(), special_objects::CLASS_TABLE);
    if table.is_reference() && table != interp.nil {
        for i in 0..heap.len(table) {
            let behavior = heap.slot(table, i);
            if !behavior.is_reference()
                || behavior == interp.nil
                || !interp.is_recorded_behavior(heap, behavior)
            {
                continue;
            }
            let Some(dictionary) =
                MethodDictionary::of_class(heap, behavior).map_err(malformed_dictionary)?
            else {
                continue;
            };
            let mut linked = None;
            for (selector, method) in dictionary.entries(heap) {
                if let Some(binding) = binding_named_in(interp, heap, method, key)? {
                    // Asked once a method matched: a behavior no path of the image reaches is
                    // never answered (the re-check of slice WS-K43, n5).
                    let reached = match linked {
                        Some(reached) => reached,
                        None => *linked.insert(is_linked_class(interp, heap, behavior)?),
                    };
                    if !reached {
                        break;
                    }
                    interp.scratch.extend([behavior, selector, binding]);
                }
            }
        }
    }
    let count = interp.scratch.len() - mark;
    let (result, rule) = match interp.new_array_to_fill(heap, process, count) {
        Ok(result) => result,
        Err(e) => {
            interp.scratch.truncate(mark);
            return Err(e);
        }
    };
    for i in 0..count {
        let element = interp.scratch[mark + i];
        if let Err(e) = interp.fill_slot(heap, rule, result, i, element) {
            interp.scratch.truncate(mark);
            return Err(e);
        }
    }
    interp.scratch.truncate(mark);
    ret(result)
}

/// Whether the class a recorded behavior is a side of — itself, or a metaclass's sole instance —
/// is linked: the root, without a superclass, or a class its superclass's SUBCLASSES hold (the
/// re-check of slice WS-K43, n5). `classBind` links a class and binds its name in one publication,
/// and neither a removal nor a new version unlinks the old class, so a linked class is one the
/// image's paths reach (`Smalltalk allClasses`, the tools' `linkedClasses`); the class an abandoned
/// definition left in the class table, or one a definition has not bound yet, is not, and
/// [`methods_holding_bindings_named`] hands out neither.
fn is_linked_class(interp: &Interpreter, heap: &Heap, behavior: Oop) -> Result<bool, VmError> {
    let this_class = rt_slot(heap, behavior, class_object::THIS_CLASS)?;
    let class = if this_class.is_reference() && this_class != interp.nil {
        this_class
    } else {
        behavior
    };
    let superclass = rt_slot(heap, class, class_object::SUPERCLASS)?;
    if !superclass.is_reference() || superclass == interp.nil {
        return Ok(true);
    }
    // The counted entries (slice WS-K81: the spare room after them is `nil`).
    crate::subclasses::links(heap, superclass, class)
}

/// The binding of the key `key`, a global's or a class variable's, the literal frame of `code` — a
/// `CompiledMethod` or a `CompiledBlock` the runtime made —, or a nested block's, holds; `None`
/// when it holds none ([`methods_holding_bindings_named`]). Blocks nest as deep as a source does,
/// so it takes no native stack for a level.
fn binding_named_in(
    interp: &Interpreter,
    heap: &Heap,
    code: Oop,
    key: Oop,
) -> Result<Option<Oop>, VmError> {
    if compiled_code_kind(interp, heap, code).is_none() {
        return Ok(None);
    }
    // The code being looked through, each with its next slot, the innermost last.
    let mut open = vec![(code, method::LITERALS_START)];
    while let Some((code, next)) = open.last_mut() {
        if *next >= heap.len(*code) {
            open.pop();
            continue;
        }
        let literal = rt_slot(heap, *code, *next)?;
        *next += 1;
        if !literal.is_reference() || literal == interp.nil {
            continue;
        }
        if compiled_code_kind(interp, heap, literal) == Some(false) {
            open.push((literal, method::LITERALS_START));
        } else if matches!(heap.tag(literal), Tag::IMMUTABLE | Tag(IMAGE_SHARED_TAG))
            && interp.is_instance_of_well_known(heap, literal, well_known_classes::ARRAY)
            && heap.len(literal) == global_binding::SLOT_COUNT
            && heap.slot(literal, global_binding::KEY) == key
        {
            return Ok(Some(literal));
        }
    }
    Ok(None)
}

// ----- a class's state read and changed without a message to it (slice WS-K44) --------------

/// A row of [`READ_OF`] or [`MODIFY_OF`]: the selector of the `Behavior class` method that
/// declares the generic primitive, the instance-side row's function it runs, and whether that row
/// is a class's alone — `Class`'s or `ValueObject class`'s, which a metaclass does not understand —
/// so that a metaclass is refused there as a send to it would be (the review of slice WS-K44, n2).
type OfRow = (&'static [u8], super::PrimFn, bool);

/// The rows `behaviorReadOf` runs (slice WS-K44; ADR-021 C.6; ADR-035's notes of the slice), by the
/// selector of the `Behavior class` reader that declares it: each the function of the instance-side
/// row a send of the reader's instance-side selector to the class would run.
const READ_OF: [OfRow; 10] = [
    (b"superclassOf:", behavior_superclass, false),
    (b"subclassesOf:", behavior_subclasses, false),
    (b"instanceVariableNamesOf:", behavior_inst_var_names, false),
    (b"instanceShapeOf:", behavior_instance_shape, false),
    (b"classVariableNamesOf:", class_variable_names, true),
    (b"classSideDeclarationsOf:", class_side_declarations, true),
    (b"methodDictionaryOf:", behavior_method_dictionary, false),
    (b"methodOf:at:", behavior_method_at, false),
    (
        b"classVariableBindingOf:at:",
        super::system::global_binding,
        true,
    ),
    (b"valueDescriptorOf:", value_descriptor, true),
];

/// The rows `behaviorModifyOf` runs (slice WS-K44), by the selector of the `Behavior class` private
/// method that declares it: the code-modification rows of `privateAddSelector:withMethod:`,
/// `privateRemoveSelector:`, `privateSealDefined`, `privateBind`, `privateUpdate:` and the boot's
/// `privateSealClassSide`.
const MODIFY_OF: [OfRow; 6] = [
    (
        b"privateIn:addSelector:withMethod:",
        behavior_install_method,
        false,
    ),
    (
        b"privateIn:removeSelector:",
        behavior_remove_selector,
        false,
    ),
    (b"privateSealDefined:", super::system::class_seal, true),
    (b"privateBind:", super::system::class_bind, true),
    (b"privateIn:update:", super::system::class_update, true),
    (
        b"privateSealClassSideOf:",
        super::system::bindings_seal,
        true,
    ),
];

/// `Behavior class >> superclassOf:` and its siblings (slice WS-K44; ADR-021 C.6): a class's
/// state read without a message to it — the instance-side row of [`READ_OF`] the declaring
/// method's selector names run on the first argument as its receiver ([`on_argument`]), so that a
/// class-side override of `superclass`, `subclasses`, `methodDictionary`, `instanceVariableNames`
/// and kin, which is legal (D6), decides nothing the tools read.
pub fn behavior_read_of(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    on_argument(interp, heap, process, call, &READ_OF)
}

/// `Behavior class >> privateIn:addSelector:withMethod:` and its siblings (slice WS-K44): a
/// class's code changed without a message to it — the code-modification row of [`MODIFY_OF`] the
/// declaring method's selector names run on the first argument as its receiver ([`on_argument`]),
/// with that row's every check (`code_change_permitted` included: the methods are private ones),
/// its world stop and its epoch advance, so that a class-side override of
/// `addSelector:withMethod:`, `removeSelector:` or a definition's steps keeps no tool's change from
/// being made.
pub fn behavior_modify_of(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    on_argument(interp, heap, process, call, &MODIFY_OF)
}

/// Runs the row of `rows` that the declaring method's selector names on the method's first
/// argument, a class or metaclass the class table records — a class alone for a class's row —, as
/// its receiver (slice WS-K44). The receiver of the `Behavior class` method plays no part: its
/// stack slot is taken out — kept in the interpreter's scratch, a root, meanwhile — so that the
/// stack is exactly a direct send's (the class, then the other arguments) and the row's own
/// function runs unchanged, its signals and its native frames included (they truncate to the
/// receiver's slot, the same for both). The slot is put back whenever the row left its operands in
/// place for the send to go on with them: a failure, whose body then runs with its own arguments, a
/// park, whose `Resend` frame issues the method's send again, and a control step that truncated
/// nothing — broader Level 0's barrier inside a primitive (`fault`), whose chain issues the send
/// again (the review's n4). The rows run through their `fun`: none of them has an attempt column
/// (`behaviorModifyOf`'s are refused in an attempt before they run, `behaviorReadOf`'s read the same
/// there) nor runs in a speculative attempt, where both generic rows are guards; a row given an
/// attempt column would need it here.
fn on_argument(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    rows: &[OfRow],
) -> Out {
    let own = call.method(interp);
    if call.arity == 0
        || call.base == 0
        || !own.is_reference()
        || !heap.format(own).holds_oops()
        || heap.len(own) <= method::SELECTOR
    {
        return Ok(PrimResult::Fail);
    }
    let selector = heap.slot(own, method::SELECTOR);
    let Ok(name) = crate::runtime::rt_bytes(heap, selector) else {
        return Ok(PrimResult::Fail);
    };
    let Some(&(_, fun, class_alone)) = rows.iter().find(|(row, _, _)| *row == name) else {
        return Ok(PrimResult::Fail);
    };
    let class = call.arg(process, 0);
    if !interp.is_recorded_behavior(heap, class)
        || (class_alone && !interp.is_class_object(heap, class))
    {
        return Ok(PrimResult::Fail);
    }
    let at = call.base - 1;
    let height = process.stack.len();
    let mark = interp.scratch.len();
    interp.scratch.push(process.stack.remove(at));
    interp.scratch.push(class);
    let direct = PrimCall {
        arity: call.arity - 1,
        ..*call
    };
    let result = fun(interp, heap, process, &direct);
    let (receiver, class) = (interp.scratch[mark], interp.scratch[mark + 1]);
    interp.scratch.truncate(mark);
    let in_place = process.stack.len() == height - 1 && process.stack.get(at) == Some(&class);
    let resumes = match result {
        Ok(PrimResult::Fail | PrimResult::Park(_)) => true,
        Ok(PrimResult::Control(_)) => in_place,
        _ => false,
    };
    if resumes {
        process.stack.insert(at.min(process.stack.len()), receiver);
    }
    result
}

// ----- compiled-code reflection and assembly (ADR-021 B.2; slice WS-B6.2) -------------------

/// Whether `oop` is a `CompiledMethod` (`Some(true)`) or a `CompiledBlock` (`Some(false)`) the
/// runtime made (`None` for anything else). Slice WS-K34: runtime-protected code alone
/// ([`Interpreter::is_runtime_code`]) — the reflection reads the code's slots and the objects they
/// name by trusted access, and a `CompiledMethod basicNew:` names whatever its maker stored.
fn compiled_code_kind(interp: &Interpreter, heap: &Heap, oop: Oop) -> Option<bool> {
    if !interp.is_runtime_code(heap, oop) {
        None
    } else if interp.is_instance_of_well_known(heap, oop, well_known_classes::COMPILED_METHOD) {
        Some(true)
    } else if interp.is_instance_of_well_known(heap, oop, well_known_classes::COMPILED_BLOCK) {
        Some(false)
    } else {
        None
    }
}

/// The bytes of a String argument read under the process's authority in its own mode
/// (ADR-019 C.11), as `compilerCompile` reads its source.
fn string_bytes(
    interp: &Interpreter,
    heap: &Heap,
    process: &mut Process,
    oop: Oop,
) -> Result<Vec<u8>, AccessFault> {
    for _ in 0..2 {
        match mt_authority::read_bytes(
            &mut InAttempt::access(&mut process.attempt),
            &interp.authority,
            &mut process.authority,
            heap,
            oop,
        ) {
            Ok(b) => return Ok(b.to_vec()),
            Err(mt_authority::Denied::Retry) => continue,
            Err(mt_authority::Denied::Fault(f)) => return Err(f),
            Err(mt_authority::Denied::Wait(lease)) => return Err(AccessFault::Coordinate(lease)),
            Err(mt_authority::Denied::Turn) => return Err(AccessFault::Turn),
            Err(mt_authority::Denied::HeldBack(mark)) => return Err(AccessFault::HeldBack(mark)),
        }
    }
    Err(AccessFault::Ownership)
}

/// `MethodModel >> privateAssembleIn: aBehavior source: aStringOrNil category: aSymbolOrNil
/// since: anEpochOrNil` (ADR-021 B.2, slice WS-B6.2): the receiver, a `MethodModel` value of `Kernel-Compiler`, read
/// back into `mt_bytecode`'s model (`crate::compiled_code`) and handed to the host
/// (`Host::assemble_method`, `mt_boot::assemble_method_into_image`), which re-verifies it with
/// `mt_bytecode::verify_method` against the class's instance size — the verifier of record: the
/// image never holds code the Rust verifier has not accepted — and lowers it through the boot's
/// own `CodeLowerer` into a `CompiledMethod` of `aBehavior` (a class or metaclass object) with
/// `aStringOrNil` as its SOURCE and `aSymbolOrNil` as its CATEGORY: the eleven header slots, the
/// literal frame with Symbols interned under the symbol lock and the `BindingReference`s resolved
/// to the image's `global_binding` objects by name, nested `BlockModel`s as `CompiledBlock`s with
/// their `CaptureManifest`s. Nothing is installed (`Behavior >> addSelector:withMethod:` installs,
/// §28.3). A model that does not verify, that names a binding bound nowhere ("undeclared
/// variable"), that was compiled for another class, that is not a value through and through, or
/// that shares its parts so often that they are far larger written out signals `CompilationError`
/// with the message; a receiver that is not a `MethodModel`, a scope
/// that is neither a class nor a metaclass the class table records (slice WS-K34), a source that
/// is neither a String nor `nil`, a category that is neither a Symbol nor `nil`, and a host
/// without a compiler fail into the body.
/// A model names instance variables by their numbers. `anEpochOrNil` is what `layoutEpoch` answered
/// before the model was compiled: where a class's layout has changed since (§28.3), nothing is
/// assembled and the answer is `nil`, and the caller compiles again. Without one the model is taken
/// for a current one. An assembled method is found and renumbered by every later change.
/// Reflective modification: the effect gate refuses it inside a transaction before it runs, and
/// it fails if reached there.
pub fn compiled_method_assemble(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    if process.txn.is_some() {
        return Ok(PrimResult::Fail);
    }
    // The numbers of the compiler, or its reader, are those of the declared order.
    #[cfg(feature = "reshape-stress")]
    let _declared = {
        let class = interp.class_of_code_or_scope(heap, call.arg(process, 0));
        class.and_then(|class| interp.in_declared_order(heap, process, Some(class)))
    };
    let model = call.receiver(process);
    let scope = call.arg(process, 0);
    let source = call.arg(process, 1);
    let category = call.arg(process, 2);
    if !model.is_reference() {
        return Ok(PrimResult::Fail);
    }
    let since = call.arg(process, 3);
    if since != interp.nil {
        let Some(since) = since.small_integer_value() else {
            return Ok(PrimResult::Fail);
        };
        if u64::try_from(since) != Ok(interp.asked_layout_epoch()) {
            return ret(interp.nil);
        }
    }
    // Slice WS-K34: a recorded class or metaclass, never one forged by `basicNew`, whose slots
    // the host would read as the scope's instance variables and class-variable bindings and
    // lower into a runtime-protected method the install primitive then trusts.
    let is_behavior = interp.is_class_object(heap, scope)
        || interp.is_instance_of_well_known(heap, scope, well_known_classes::METACLASS);
    if !is_behavior || !interp.is_recorded_behavior(heap, scope) {
        return Ok(PrimResult::Fail);
    }
    let source = if source == interp.nil {
        None
    } else if interp.is_instance_of_well_known(heap, source, well_known_classes::STRING) {
        match string_bytes(interp, heap, process, source) {
            Ok(bytes) => Some(String::from_utf8_lossy(&bytes).into_owned()),
            Err(f) => return Ok(fault(interp, heap, process, call, f)),
        }
    } else {
        return Ok(PrimResult::Fail);
    };
    let category = if category == interp.nil {
        None
    } else if interp.is_instance_of_well_known(heap, category, well_known_classes::SYMBOL) {
        // A Symbol under construction is storage of whoever builds it.
        match string_bytes(interp, heap, process, category) {
            Ok(bytes) => Some(String::from_utf8_lossy(&bytes).into_owned()),
            Err(f) => return Ok(fault(interp, heap, process, call, f)),
        }
    } else {
        return Ok(PrimResult::Fail);
    };
    let method = match crate::compiled_code::method_from_model(interp, heap, model) {
        Ok(method) => method,
        Err(message) => {
            return interp.signal_from_primitive(heap, process, call, "CompilationError", &message);
        }
    };
    let assembled = super::system::with_host(interp, heap, process, |host, heap, roots| {
        host.assemble_method(
            heap,
            roots,
            &method,
            scope,
            source.as_deref(),
            category.as_deref(),
            Default::default(),
        )
    });
    match assembled {
        Ok(assembled) => ret(assembled),
        Err(crate::traits::HostError::Compilation(message)) => {
            interp.signal_from_primitive(heap, process, call, "CompilationError", &message)
        }
        Err(_) => Ok(PrimResult::Fail),
    }
}

/// `CompiledMethod >> bytecodes`, `CompiledBlock >> bytecodes` (ADR-021 B.2): a fresh
/// `ByteArray` copy of the code's bytecodes, for the fixpoint's comparison (B.4). Compiled code
/// stays runtime-protected (§28.2); the copy is a value.
pub fn method_bytecodes(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    // The numbers of the compiler, or its reader, are those of the declared order.
    #[cfg(feature = "reshape-stress")]
    let _declared = {
        let class = interp.class_of_code_or_scope(heap, call.receiver(process));
        class.and_then(|class| interp.in_declared_order(heap, process, Some(class)))
    };
    let code = call.receiver(process);
    if compiled_code_kind(interp, heap, code).is_none() {
        return Ok(PrimResult::Fail);
    }
    let bytes = crate::runtime::rt_bytes(heap, rt_slot(heap, code, method::BYTECODES)?)?.to_vec();
    ret(interp.new_byte_value(heap, process, well_known_classes::BYTE_ARRAY, &bytes)?)
}

/// `CompiledMethod >> literals`, `CompiledBlock >> literals` (ADR-021 B.2): a fresh `Array` copy
/// of the literal frame — immediates, values, the image's binding objects, nested
/// `CompiledBlock`s, `LiteralArray`s — in literal order, for the fixpoint's comparison
/// (B.4); no address is exposed (§31), and a binding object or a block is answered as the
/// reference the frame holds, so that two frames compare it by identity.
pub fn method_literals(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let code = call.receiver(process);
    if compiled_code_kind(interp, heap, code).is_none() {
        return Ok(PrimResult::Fail);
    }
    let count = heap.len(code).saturating_sub(method::LITERALS_START);
    let (result, rule) = interp.new_array_to_fill(heap, process, count)?;
    let mark = interp.scratch.len();
    interp.scratch.push(result);
    for i in 0..count {
        let code = call.receiver(process);
        let literal = rt_slot(heap, code, method::LITERALS_START + i)?;
        let result = interp.scratch[mark];
        if let Err(e) = interp.fill_slot(heap, rule, result, i, literal) {
            interp.scratch.truncate(mark);
            return Err(e);
        }
    }
    let result = interp.scratch[mark];
    interp.scratch.truncate(mark);
    ret(result)
}

/// `CompiledMethod >> header`, `CompiledBlock >> header` (ADR-021 B.2): for a method
/// `{ numArgs. numTemps. maxStack. primitiveName. category }` (the name Symbol of the primitive
/// declaration or `nil`, the CATEGORY Symbol or `nil`); for a block `{ numArgs. numTemps.
/// maxStack. homeDepth. hasNonLocalReturn }` — a block has no primitive and no category, and B.2
/// asks for its `homeDepth` beside the manifest it already answers.
pub fn method_header(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let code = call.receiver(process);
    let Some(is_method) = compiled_code_kind(interp, heap, code) else {
        return Ok(PrimResult::Fail);
    };
    // The Array first: its allocation may collect, and the primitive's name and the category
    // are Symbols, heap objects a collection moves — so the fields are read from the receiver
    // as it is after the allocation (filling allocates nothing).
    let (result, rule) = interp.new_array_to_fill(heap, process, 5)?;
    let code = call.receiver(process);
    let mut fields = [
        rt_slot(heap, code, method::NUM_ARGS)?,
        rt_slot(heap, code, method::NUM_TEMPS)?,
        rt_slot(heap, code, method::MAX_STACK)?,
        interp.nil,
        interp.nil,
    ];
    if is_method {
        let declaration = rt_slot(heap, code, method::PRIMITIVE)?;
        if !declaration.is_null() && declaration != interp.nil {
            fields[3] = rt_slot(
                heap,
                declaration,
                crate::placeholders::primitive_declaration::PLACEHOLDER_NAME,
            )?;
        }
        fields[4] = rt_slot(heap, code, method::CATEGORY)?;
    } else {
        fields[3] = rt_slot(heap, code, block::HOME_DEPTH)?;
        fields[4] = rt_slot(heap, code, block::CONTAINS_NLR)?;
    }
    for (i, field) in fields.iter().enumerate() {
        interp.fill_slot(heap, rule, result, i, *field)?;
    }
    ret(result)
}

/// `CompiledMethod >> temps`, `CompiledBlock >> temps` (ADR-021 B.2): one fresh `{ name. kind }`
/// Array per temporary slot, in slot order, the kind `#argument`, `#temporary` or `#binding` as
/// the TEMPS slot holds it (ADR-005; B.2's `#cell` is the TEMPS slot's `#temporary`), the name a
/// Symbol (a compiler-generated slot has a name such as `#'limit#1'`). The names are answered
/// beside the kinds so that a comparison or a report can name the slot.
pub fn method_temps(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let code = call.receiver(process);
    if compiled_code_kind(interp, heap, code).is_none() {
        return Ok(PrimResult::Fail);
    }
    let temps = rt_slot(heap, code, method::TEMPS)?;
    let count = if temps.is_null() || temps == interp.nil {
        0
    } else {
        heap.len(temps)
    };
    let (result, rule) = interp.new_array_to_fill(heap, process, count)?;
    let mark = interp.scratch.len();
    interp.scratch.push(result);
    for i in 0..count {
        let pair = match interp.new_array(heap, process, 2) {
            Ok(pair) => pair,
            Err(e) => {
                interp.scratch.truncate(mark);
                return Err(e);
            }
        };
        let code = call.receiver(process);
        let temps = rt_slot(heap, code, method::TEMPS)?;
        let declaration = rt_slot(heap, temps, i)?;
        let name = rt_slot(heap, declaration, 0)?;
        let kind = rt_slot(heap, declaration, 1)?;
        let result = interp.scratch[mark];
        let filled = interp
            .fill_slot(heap, rule, pair, 0, name)
            .and_then(|()| interp.fill_slot(heap, rule, pair, 1, kind))
            .and_then(|()| interp.fill_slot(heap, rule, result, i, pair));
        if let Err(e) = filled {
            interp.scratch.truncate(mark);
            return Err(e);
        }
    }
    let result = interp.scratch[mark];
    interp.scratch.truncate(mark);
    ret(result)
}

/// `CompiledMethod >> disassembly`, `CompiledBlock >> disassembly` (ADR-021 B.2): the Rust
/// disassembler's text of the code read back from the heap (`crate::compiled_code`) —
/// `mt_bytecode::disassemble_method` for a method, every nested block included, and
/// `disassemble_code` (the instructions alone) for a block — as a fresh String, for the
/// fixpoint's report (B.4). A numeric literal prints its value (the heap keeps no literal texts);
/// no address (§31). Fails for code the conversion cannot read.
pub fn method_disassemble(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    // The numbers of the compiler, or its reader, are those of the declared order.
    #[cfg(feature = "reshape-stress")]
    let _declared = {
        let class = interp.class_of_code_or_scope(heap, call.receiver(process));
        class.and_then(|class| interp.in_declared_order(heap, process, Some(class)))
    };
    let code = call.receiver(process);
    let Some(is_method) = compiled_code_kind(interp, heap, code) else {
        return Ok(PrimResult::Fail);
    };
    let text = if is_method {
        match crate::compiled_code::method_from_heap(interp, heap, code) {
            Ok(method) => mt_bytecode::disassemble_method(&method),
            Err(_) => return Ok(PrimResult::Fail),
        }
    } else {
        match crate::compiled_code::block_from_heap(interp, heap, code) {
            Ok(mt_bytecode::Literal::Block(ref block)) => {
                mt_bytecode::disassemble_code(&block.bytecodes, &block.literals, &block.temps)
            }
            _ => return Ok(PrimResult::Fail),
        }
    };
    ret(interp.new_string(heap, process, &text)?)
}

/// `PrimitiveModel class >> registeredEffectOf: aSymbol` (ADR-021 B.2; slice WS-B6.2): the
/// effect category of §30.1 this binary's primitive table registers for the primitive named
/// `aSymbol`, as its Symbol (`#pure`, `#immutableRead`, ...), or `nil` for a name no table
/// registers — what `mt_compiler`'s `GlobalScope::primitive_effect` answers the Rust compiler, so
/// that the in-image compiler records the registry's category over the pragma's (ADR-006 hook 9)
/// and refuses a declaration that contradicts it, as the Rust compiler does. A placeholder row
/// answers its registered effect like any other. Pure: the table is a constant of the binary.
pub fn primitive_effect(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let name = call.arg(process, 0);
    if !interp.is_instance_of_well_known(heap, name, well_known_classes::SYMBOL)
        || !heap.is_completed(name)
    {
        return Ok(PrimResult::Fail);
    }
    let effect = {
        let bytes = crate::runtime::rt_bytes(heap, name)?;
        interp
            .registry()
            .lookup(bytes)
            .map(|id| interp.registry().entry(id).effect.symbol())
    };
    match effect {
        Some(symbol) => ret(interp.intern(heap, process, symbol.as_bytes())?),
        None => ret(interp.nil),
    }
}

#[cfg(test)]
mod tests {
    use mt_core::ClassIndex;

    use super::{MODIFY_OF, PlainElements, READ_OF};
    use crate::primitives::{EscapeClass, PRIMITIVES, PrimitiveEntry};

    /// What is known of a class holds for its epoch alone, and for no other class.
    #[test]
    fn a_class_is_asked_again_about_its_elements_under_another_epoch() {
        let class = |k: u32| ClassIndex::new(k).unwrap();
        let mut known = PlainElements::default();
        assert!(!known.has(class(0), 0) && !known.has_own(class(0), 0));
        known.add(class(3), 7, true);
        known.add(class(4), 7, false);
        assert!(known.has(class(3), 7) && !known.has_own(class(3), 7));
        assert!(!known.has(class(4), 7) && known.has_own(class(4), 7));
        assert!(!known.has(class(3), 8) && !known.has_own(class(4), 8));
        // Two classes of one place: the later one.
        let twin = (5..)
            .map(class)
            .find(|c| PlainElements::place(*c) == PlainElements::place(class(3)));
        let twin = twin.unwrap();
        known.add(twin, 7, true);
        assert!(known.has(twin, 7) && !known.has(class(3), 7) && !known.has_own(class(3), 7));
        known.add(class(3), 8, true);
        assert!(known.has(class(3), 8) && !known.has(twin, 8) && !known.has_own(class(4), 8));
    }

    /// The well-known classes with elements keep out of each other's way.
    #[test]
    fn the_collections_of_the_kernel_have_places_of_their_own() {
        use mt_core::layout::well_known_classes as w;
        let mut places = [w::ARRAY, w::LITERAL_ARRAY, w::BYTE_ARRAY]
            .map(|k| PlainElements::place(ClassIndex::new(k as u32).unwrap()));
        places.sort_unstable();
        assert!(places.windows(2).all(|two| two[0] != two[1]), "{places:?}");
    }

    #[test]
    fn every_reader_behavior_read_of_runs_is_a_safe_row() {
        // ADR-037 B.2 (slice WS-Y1; its review's item 7): `behaviorReadOf` is safe because every
        // reader it runs on its argument is the function of a safe row of the kernel's table. A
        // reader added to `READ_OF` must be a row's and audited safe first. A linker that folded
        // two functions into one (slice WS-K61) could only add rows to a reader's, and those must
        // be safe too; `behaviorModifyOf`'s rows, code modification, are none of them.
        assert_eq!(READ_OF.len(), 10);
        for (selector, reader, _) in READ_OF {
            let rows: Vec<&PrimitiveEntry> = PRIMITIVES
                .iter()
                .filter(|row| std::ptr::fn_addr_eq(row.fun, reader))
                .collect();
            let selector = String::from_utf8_lossy(selector);
            assert!(!rows.is_empty(), "{selector}'s reader is a row's function");
            for row in rows {
                assert_eq!(row.escape, EscapeClass::Safe, "{selector}: {}", row.name);
            }
        }
        let read_of = PRIMITIVES
            .iter()
            .find(|row| row.name == "behaviorReadOf")
            .expect("the row");
        assert_eq!(read_of.escape, EscapeClass::Safe);
        for (selector, modifier, _) in MODIFY_OF {
            for row in PRIMITIVES
                .iter()
                .filter(|row| std::ptr::fn_addr_eq(row.fun, modifier))
            {
                assert_eq!(
                    row.escape,
                    EscapeClass::Freeze,
                    "{}: {}",
                    String::from_utf8_lossy(selector),
                    row.name
                );
            }
        }
    }
}
