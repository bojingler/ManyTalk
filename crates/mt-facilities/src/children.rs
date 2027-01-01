//! The child failures a structured failure brings into its description (§8.9, §19.11.9, §27.6.6;
//! ADR-011 F.2, ADR-020 F.2): each is a `FailureDescription` already, made when the child settled,
//! and it becomes one of the root's `CAUSES` ([`Limits::children`](crate::failure::Limits)). A
//! structured failure can also be a cause: the failure of a collection in a scope's body, say, is the cause
//! of the scope's. The child failures of such a one become the `CAUSES` of its own description.
//!
//! **As itself**, where everything it holds may reach the recipient: the boundary engine judges the
//! description and what lies below it, and it is read-only, so the root refers to it.
//!
//! **Described again** otherwise: at an abort boundary the descriptions of an attempt's children
//! lie in the chunks the rollback discards (§19.5), and one made for a process may hold a reference
//! that only that process may have. The copy goes through the encoder like an exception does — each
//! field by the kind its schema declares, a value copied out of the attempt, a reference judged for
//! this recipient —, so that what may not cross is left out, `OMITTED`, with descriptive delivery
//! (§19.11.6). The causes of a copied description follow it, each as itself or described again, and
//! so does its lapsed offer (`offers::again`). A description that several paths reach is copied once.
//!
//! **In a field**, too: a `TransactionFailure` and an `IndependentFailure` stand for another failure,
//! whose description they carry, and cross further boundaries as themselves (§19.8; ADR-019 L.6). At
//! the second one that description belongs to the scope that is discarded, and the field has a copy
//! ([`carried_description`]). A program's own schema has no such field: a `#survivingReference` to a
//! description of the discarded scope is refused as to any other object of it (§19.5).
//!
//! **Within one payload**: the copies of an export share one pair of limits (`payload_nodes`,
//! `payload_bytes`), in which each distinct value counts once and each copied description is a
//! position, and there are at most [`Limits::child_failures`](crate::failure::Limits) of them. They
//! are made level by level, in the aggregate's order: a limit keeps the earliest entries of the
//! nearest levels (§27.6.6), and the description whose causes end there says `TRUNCATED`. The
//! structured failures among the causes come after the exception itself, with the same limits, and
//! altogether they bring no more entries than one aggregate retains
//! ([`Limits::aggregate_entries`](crate::failure::Limits)). `TRUNCATED` is also said by
//! the root when the aggregate itself retains fewer failures than there were, or one that nothing
//! could be told of, or failures of the operation itself, which are none of its children's (§10.5) and
//! stay the exception's alone. No recursion follows the nesting.

use mt_authority::boundary::Mode;
use mt_core::layout::{
    exception_escape_schema as es, failure_description as fd, structured_failure,
    well_known_classes as w,
};
use mt_core::{Oop, Tag};
use mt_heap::Heap;
use mt_interp::{Interpreter, VmError};
use mt_process::Process;

use crate::carry::attempt;
use crate::failure::{
    Attempt, Draft, Encoder, Fallback, Kind, Limits, Summary, build_description, reporting_array,
};
use crate::offers;
use crate::support::{Pins, is_kind_of, is_nil, is_well_known, rt_slot, symbol_is};

/// A description made again: handles of the original, of the copy and of the copy's causes.
struct Again {
    source: usize,
    copy: usize,
    causes: Vec<usize>,
    cut: bool,
}

/// The child failures of one export: of its exception, and then of the structured failures among the
/// causes of that, the nearest first. They share one payload, the encoder's, one list of copies and,
/// behind the exception's own, one count of entries
/// ([`Limits::aggregate_entries`](crate::failure::Limits)), so that a chain of such failures brings no more
/// into its description than one of them.
pub(crate) struct ChildFailures {
    copies: Vec<Again>,
    /// The entries that the next exception may bring.
    room: usize,
    /// The entries that the causes may bring altogether, less those the exception has brought.
    entries: usize,
}

impl ChildFailures {
    /// Of an export under `limits`; one that takes no children leaves them all out, and says so.
    pub(crate) fn new(limits: &Limits) -> ChildFailures {
        ChildFailures {
            copies: Vec::new(),
            room: if limits.children { usize::MAX } else { 0 },
            entries: if limits.children {
                limits.aggregate_entries
            } else {
                0
            },
        }
    }

    /// Adds to `causes` the child failures that the exception behind `exception`, when it is a
    /// structured operation's, retains as descriptions, as [`child_failures`] does. The first
    /// exception asked for is the export's own, whose entries have the first claim.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn of(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        pins: &Pins,
        encoder: &mut Encoder<'_>,
        exception: usize,
        causes: &mut Vec<usize>,
    ) -> Attempt<bool> {
        let before = causes.len();
        let (copies, room) = (&mut self.copies, self.room);
        let cut = attempt!(child_failures(
            interp, heap, process, pins, encoder, exception, copies, room, causes
        ));
        self.entries = self.entries.saturating_sub(causes.len() - before);
        self.room = self.entries;
        Ok(Ok(cut))
    }
}

/// Adds to `causes` the first `room` child failures that the exception behind `exception`, when it is a
/// structured operation's, retains as descriptions; `copies` are the export's so far. Answers whether
/// the export leaves any out, or a failure of the operation itself. The fields are the program's to write
/// (`instVarNamed:put:`): a list of children that is no Array, or that the execution may not read
/// (§19.11.5), is left out as a whole.
#[allow(clippy::too_many_arguments)]
fn child_failures(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    pins: &Pins,
    encoder: &mut Encoder<'_>,
    exception: usize,
    copies: &mut Vec<Again>,
    room: usize,
    causes: &mut Vec<usize>,
) -> Attempt<bool> {
    let structured = pins.get(interp, exception);
    if !is_kind_of(interp, heap, structured, w::STRUCTURED_FAILURE)? {
        return Ok(Ok(false));
    }
    // Nothing is allocated until the children are held.
    let omitted = encoder.field(
        interp,
        heap,
        process,
        structured,
        structured_failure::OMITTED,
    )?;
    let truncated = encoder.field(
        interp,
        heap,
        process,
        structured,
        structured_failure::TRUNCATED,
    )?;
    let mut cut = omitted
        .and_then(Oop::small_integer_value)
        .is_some_and(|n| n > 0)
        || truncated == Some(interp.true_object());
    let operations = encoder.field(
        interp,
        heap,
        process,
        structured,
        structured_failure::OPERATION_FAILURES,
    )?;
    cut |= operations.is_some_and(|list| {
        let empty = interp.is_array(heap, list)
            && encoder.readable(interp, heap, process, list)
            && heap.len(list) == 0;
        !is_nil(interp, list) && !empty
    });
    let failures = encoder.field(
        interp,
        heap,
        process,
        structured,
        structured_failure::FAILURES,
    )?;
    let mut children = Vec::new();
    match failures {
        Some(failures) if is_nil(interp, failures) => {}
        Some(failures)
            if interp.is_array(heap, failures)
                && encoder.readable(interp, heap, process, failures) =>
        {
            for k in 0..heap.len(failures) {
                let child = encoder.field(interp, heap, process, failures, k)?;
                if let Some(child) = child
                    && is_well_known(interp, heap, child, w::FAILURE_DESCRIPTION)
                    && heap.tag(child) == Tag::VALUE
                {
                    children.push(pins.hold(interp, child));
                } else {
                    // A minimal record (§27.6.4) stays the exception's alone.
                    cut = true;
                }
            }
        }
        _ => cut = true,
    }
    if encoder.conflict.is_some() {
        return Ok(Ok(cut));
    }
    let from = copies.len();
    cut |= children.len() > room;
    for child in children.into_iter().take(room) {
        let kept = retained(interp, heap, process, pins, encoder, copies, child);
        match attempt!(kept) {
            Some(kept) => causes.push(kept),
            None => {
                cut = true;
                break;
            }
        }
    }
    attempt!(settle(interp, heap, process, pins, encoder, copies, from));
    Ok(Ok(cut))
}

/// What the structured failure `failure` holds of the failure of its scope's body besides the exception that
/// is its cause (§10.8; `structured_failure::BODY_FAILURE`): the description, for an export that may not
/// read the exception. `None` for any other object, and where there is none.
pub(crate) fn failure_of_body(
    interp: &Interpreter,
    heap: &Heap,
    process: &mut Process,
    encoder: &mut Encoder<'_>,
    failure: Oop,
) -> Result<Option<Oop>, VmError> {
    if !is_kind_of(interp, heap, failure, w::STRUCTURED_FAILURE)? {
        return Ok(None);
    }
    let slot = structured_failure::BODY_FAILURE;
    let held = encoder.field(interp, heap, process, failure, slot)?;
    Ok(held.filter(|&held| is_description(interp, heap, held)))
}

/// Whether the runtime has made `value` as a `FailureDescription`.
fn is_description(interp: &Interpreter, heap: &Heap, value: Oop) -> bool {
    is_well_known(interp, heap, value, w::FAILURE_DESCRIPTION) && heap.tag(value) == Tag::VALUE
}

/// What the body of a scope had on offer when it failed, for the cause of the scope failure `failure`
/// (§10.8: "The offer belongs to that entry"): the offer, `nil` where there was none, or `true` where it
/// may have been lost. The exception has a slot for it as well, but that goes with its latest signal, which
/// can have ended another scope since. `None` where the exception's slot is all there is: for any other
/// object, and for a cause that a program has set.
pub(crate) fn offer_of_body(
    interp: &Interpreter,
    heap: &Heap,
    process: &mut Process,
    encoder: &mut Encoder<'_>,
    failure: Oop,
) -> Result<Option<Oop>, VmError> {
    if !is_kind_of(interp, heap, failure, w::STRUCTURED_FAILURE)? {
        return Ok(None);
    }
    // The runtime names the operation in every failure that it makes.
    let kind = encoder.field(interp, heap, process, failure, structured_failure::KIND)?;
    if kind.is_none_or(|kind| is_nil(interp, kind)) {
        return Ok(None);
    }
    let slot = structured_failure::BODY_FAILURE;
    let Some(held) = encoder.field(interp, heap, process, failure, slot)? else {
        return Ok(None);
    };
    if is_description(interp, heap, held) {
        return rt_slot(heap, held, fd::LAPSED_OFFER).map(Some);
    }
    Ok((is_nil(interp, held) || held == interp.true_object()).then_some(held))
}

/// The description behind `source` among the causes of this export: itself where the recipient may have
/// it, else made again, with its own causes and its lapsed offer. `None` without room for it.
pub(crate) fn description_among_causes(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    pins: &Pins,
    encoder: &mut Encoder<'_>,
    source: usize,
) -> Attempt<Option<usize>> {
    let mut copies = Vec::new();
    let kept = retained(interp, heap, process, pins, encoder, &mut copies, source);
    let kept = attempt!(kept);
    attempt!(settle(interp, heap, process, pins, encoder, &mut copies, 0));
    Ok(Ok(kept))
}

/// The copy of the description `value`, a field of an exception of `schema` that the recipient may not
/// have as it is, where the exception is the runtime's delivery of another failure; `None` for any
/// other, whose field is a violation. The payload counts it as it counts a child failure, and `cut` is
/// set where that leaves no room. A summary has none: it admits only what its schema names.
#[allow(clippy::too_many_arguments)]
pub(crate) fn carried_description(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    encoder: &mut Encoder<'_>,
    schema: Oop,
    value: Oop,
    cut: &mut bool,
) -> Attempt<Option<Oop>> {
    if encoder.mode == Mode::Summary
        || !is_well_known(interp, heap, value, w::FAILURE_DESCRIPTION)
        || heap.tag(value) != Tag::VALUE
        || !delivers_another(interp, heap, schema)?
    {
        return Ok(Ok(None));
    }
    // The runtime nests none in another; a program can, and this recursion follows it.
    if encoder.nested >= usize::from(encoder.limits.causal_depth) {
        *cut = true;
        return Ok(Ok(None));
    }
    encoder.nested += 1;
    let pins = Pins::open(interp);
    let made = (|| -> Attempt<Option<Oop>> {
        let mut copies = Vec::new();
        let source = pins.hold(interp, value);
        let kept = retained(interp, heap, process, &pins, encoder, &mut copies, source);
        let Some(kept) = attempt!(kept) else {
            *cut = true;
            return Ok(Ok(None));
        };
        attempt!(settle(
            interp,
            heap,
            process,
            &pins,
            encoder,
            &mut copies,
            0
        ));
        Ok(Ok(Some(pins.get(interp, kept))))
    })();
    pins.release(interp);
    encoder.nested -= 1;
    made
}

/// Whether `schema` is that of a class whose instances the runtime delivers in the place of another
/// failure, with its description.
fn delivers_another(interp: &Interpreter, heap: &Heap, schema: Oop) -> Result<bool, VmError> {
    let class = rt_slot(heap, schema, es::EXCEPTION_CLASS)?;
    let index = interp.class_index_of_class(heap, class).ok();
    Ok(index.is_some()
        && [w::TRANSACTION_FAILURE, w::INDEPENDENT_FAILURE]
            .into_iter()
            .any(|known| interp.well_known_class(known) == index))
}

/// Gives every description of `copies` behind the first `from`, which have them, its causes, each as
/// itself or as a further copy, which joins `copies`, and makes them read-only.
fn settle(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    pins: &Pins,
    encoder: &mut Encoder<'_>,
    copies: &mut Vec<Again>,
    from: usize,
) -> Attempt<()> {
    let mut next = from;
    while next < copies.len() {
        let source = copies[next].source;
        for k in 0..causes_of(interp, heap, pins, source)?.map_or(0, |list| heap.len(list)) {
            let Some(list) = causes_of(interp, heap, pins, source)? else {
                break;
            };
            let cause = pins.hold(interp, rt_slot(heap, list, k)?);
            let kept = retained(interp, heap, process, pins, encoder, copies, cause);
            match attempt!(kept) {
                Some(kept) => copies[next].causes.push(kept),
                None => {
                    copies[next].cut = true;
                    break;
                }
            }
        }
        next += 1;
    }
    for again in copies[from..].iter() {
        attempt!(finish(interp, heap, process, pins, encoder, again));
    }
    Ok(Ok(()))
}

/// The causes of the description behind `description`.
fn causes_of(
    interp: &Interpreter,
    heap: &Heap,
    pins: &Pins,
    description: usize,
) -> Result<Option<Oop>, VmError> {
    let list = rt_slot(heap, pins.get(interp, description), fd::CAUSES)?;
    Ok((list.is_reference() && !is_nil(interp, list)).then_some(list))
}

/// The description behind `child` as this export holds it: itself where the recipient may have it
/// with everything it holds, else its copy, which joins `copies`. `None` when the limits admit no
/// further copy.
fn retained(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    pins: &Pins,
    encoder: &mut Encoder<'_>,
    copies: &mut Vec<Again>,
    child: usize,
) -> Attempt<Option<usize>> {
    let description = pins.get(interp, child);
    if encoder.admissible(interp, heap, description) {
        return Ok(Ok(Some(child)));
    }
    let made = (copies.iter()).find(|again| pins.get(interp, again.source) == description);
    if let Some(again) = made {
        return Ok(Ok(Some(again.copy)));
    }
    if copies.len() >= encoder.limits.child_failures || !interp.exported_mut().carried.position() {
        return Ok(Ok(None));
    }
    let copy = attempt!(described_again(interp, heap, process, encoder, child));
    let copy = pins.hold(interp, copy);
    copies.push(Again {
        source: child,
        copy,
        causes: Vec::new(),
        cut: false,
    });
    Ok(Ok(Some(copy)))
}

/// A description like the one behind `source`, for this export: unfrozen, its `CAUSES` `nil`. The
/// summary of an offer is one, too (`offers::again`).
pub(crate) fn described_again(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    encoder: &mut Encoder<'_>,
    source: usize,
) -> Attempt<Oop> {
    // The caller pins the copy before anything else is allocated.
    let pins = Pins::open(interp);
    let made = (|| -> Attempt<Oop> {
        let slot = |interp: &Interpreter, heap: &Heap, index: usize| {
            rt_slot(heap, pins.get(interp, source), index)
        };
        let schema = slot(interp, heap, fd::SCHEMA)?;
        let tag = slot(interp, heap, fd::TAG)?;
        let class_name = slot(interp, heap, fd::CLASS_NAME)?;
        let text = slot(interp, heap, fd::MESSAGE_TEXT)?;
        let mut draft = Draft {
            tag: pins.hold(interp, tag),
            schema: (!is_nil(interp, schema)).then(|| pins.hold(interp, schema)),
            class_name: pins.hold(interp, class_name),
            typed: symbol_is(heap, slot(interp, heap, fd::DELIVERY)?, b"typed"),
            message_text: None,
            fields: Vec::new(),
            omitted: slot(interp, heap, fd::OMITTED)? == interp.true_object(),
            truncated: slot(interp, heap, fd::TRUNCATED)? == interp.true_object(),
            summary: None,
        };
        let delivery = slot(interp, heap, fd::DELIVERY)?;
        let whole = symbol_is(heap, delivery, b"minimal") || symbol_is(heap, delivery, b"fallback");
        let class = slot(interp, heap, fd::EXCEPTION_CLASS)?;
        if !is_nil(interp, class) {
            let class = pins.hold(interp, class);
            let names = slot(interp, heap, fd::WITHHELD)?;
            let withheld = (0..heap.len(names))
                .map(|k| Ok(pins.hold(interp, rt_slot(heap, names, k)?)))
                .collect::<Result<_, VmError>>()?;
            // The copy takes the reason of a fallback from the original, below.
            let fallback = whole.then_some(Fallback::Withheld);
            draft.summary = Some(Summary {
                class,
                withheld,
                fallback,
            });
        }
        if encoder.is_text(interp, heap, text) {
            let cut = &mut draft.truncated;
            let text = attempt!(encoder.encode_text(interp, heap, process, text, cut));
            draft.omitted |= text.is_none();
            draft.message_text = text.map(|text| pins.hold(interp, text));
        }
        attempt!(fields_again(
            interp, heap, process, encoder, &pins, source, &mut draft
        ));
        let placement = encoder.placement();
        let origin = process.pid;
        let built = build_description(interp, heap, process, &pins, &draft, placement, origin);
        let copy = pins.hold(interp, attempt!(built));
        let offer = pins.hold(interp, slot(interp, heap, fd::LAPSED_OFFER)?);
        let offer = attempt!(offers::again(interp, heap, process, encoder, offer));
        let copy = pins.get(interp, copy);
        placement.fill(heap, copy, fd::LAPSED_OFFER, offer)?;
        // What the copy tells of the failure itself: the process it arose in, and the delivery and
        // reason of one that was made without the fields.
        for index in [fd::ORIGIN, fd::REASON] {
            placement.fill(heap, copy, index, slot(interp, heap, index)?)?;
        }
        if whole {
            let delivery = slot(interp, heap, fd::DELIVERY)?;
            placement.fill(heap, copy, fd::DELIVERY, delivery)?;
        }
        Ok(Ok(copy))
    })();
    pins.release(interp);
    made
}

/// The fields of the description behind `source`, each encoded again by the kind its schema
/// declares, into `draft`: in their order, the projections last to count (the failure module).
fn fields_again(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    encoder: &mut Encoder<'_>,
    pins: &Pins,
    source: usize,
    draft: &mut Draft,
) -> Attempt<()> {
    let Some(schema) = draft.schema else {
        return Ok(Ok(()));
    };
    let mut fields = Vec::new();
    let pairs = rt_slot(heap, pins.get(interp, source), fd::FIELDS)?;
    if pairs.is_reference() && !is_nil(interp, pairs) {
        for i in 0..heap.len(pairs) {
            let pair = rt_slot(heap, pairs, i)?;
            let (name, value) = (rt_slot(heap, pair, 0)?, rt_slot(heap, pair, 1)?);
            // What a summary has in the place of a field is a value, whatever the field's kind.
            let withheld = (draft.summary.iter().flat_map(|summary| &summary.withheld))
                .any(|&withheld| pins.get(interp, withheld) == name);
            let kind = if withheld {
                Some(Kind::CompletedValue)
            } else {
                declared_kind(interp, heap, pins.get(interp, schema), name)?
            };
            fields.push((i, pins.hold(interp, name), pins.hold(interp, value), kind));
        }
    }
    fields.sort_by_key(|&(i, _, _, kind)| (kind == Some(Kind::Projection), i));
    let mut encoded = Vec::with_capacity(fields.len());
    for (i, name, value, kind) in fields {
        let mark = interp.exported().carried.mark();
        let mut field = None;
        if let Some(kind) = kind {
            let (value, cut) = (pins.get(interp, value), &mut draft.truncated);
            field = attempt!(encoder.encode_value(interp, heap, process, value, kind, cut));
        }
        if field.is_none() && kind == Some(Kind::SurvivingReference) {
            let (schema, value) = (pins.get(interp, schema), pins.get(interp, value));
            let cut = &mut draft.truncated;
            let made = carried_description(interp, heap, process, encoder, schema, value, cut);
            field = attempt!(made);
        }
        if let Some(value) = field {
            encoded.push((i, name, pins.hold(interp, value)));
        } else {
            interp.exported_mut().carried.back_to(mark);
            draft.omitted = true;
            draft.typed = false;
        }
    }
    encoded.sort_unstable_by_key(|&(i, ..)| i);
    draft.fields = (encoded.into_iter())
        .map(|(_, name, value)| (name, value))
        .collect();
    Ok(Ok(()))
}

/// The kind `schema` declares for the field `name`.
fn declared_kind(
    interp: &Interpreter,
    heap: &Heap,
    schema: Oop,
    name: Oop,
) -> Result<Option<Kind>, VmError> {
    let declared = rt_slot(heap, schema, es::FIELDS)?;
    if is_nil(interp, declared) {
        return Ok(None);
    }
    for i in 0..heap.len(declared) {
        let pair = rt_slot(heap, declared, i)?;
        if rt_slot(heap, pair, 0)? == name {
            return Ok(Kind::parse(heap, rt_slot(heap, pair, 1)?));
        }
    }
    Ok(None)
}

/// Gives the copy of `again` its causes and makes it read-only.
fn finish(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    pins: &Pins,
    encoder: &Encoder<'_>,
    again: &Again,
) -> Attempt<()> {
    let placement = encoder.placement();
    let len = again.causes.len();
    let causes = attempt!(reporting_array(interp, heap, process, len, placement));
    for (k, &cause) in again.causes.iter().enumerate() {
        placement.fill(heap, causes, k, pins.get(interp, cause))?;
    }
    heap.set_tag(causes, Tag::VALUE);
    let copy = pins.get(interp, again.copy);
    placement.fill(heap, copy, fd::CAUSES, causes)?;
    if again.cut {
        placement.fill(heap, copy, fd::TRUNCATED, interp.true_object())?;
    }
    heap.set_tag(copy, Tag::VALUE);
    Ok(Ok(()))
}
