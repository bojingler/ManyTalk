//! The description of what a failing process or transaction offered (§19.12.3, §19.12.11; ADR-041 H):
//! an `OfferDescription` ([`mt_core::layout::offer_description`]) in the failure's description, made
//! by the same encoder within the same payload.
//!
//! It is for every reader, so each part of it only describes. The rows of the restarts hold what
//! their establishment recorded, all of it values: names, report texts, declarations. The summary is
//! a second description of the exception ([`Mode::Summary`]; `mt_authority::boundary`), which leaves
//! out what the recipient of the failure alone may have. The two are judged apart: that a field may
//! not be in the summary changes nothing about the failure, and the restarts are listed whatever
//! becomes of the summary.
//!
//! The runtime recorded the restarts before their frames went (`mt_interp::offers`). At an abort
//! boundary the record, and what it holds, may lie in the chunks that the rollback discards; so all
//! of it is copied out like the values of a payload ([`Encoder::carry`]).

use mt_authority::boundary::{Mode, Recipient};
use mt_core::layout::{
    class_object, exception_escape_schema as es, failure_description as fd,
    offer_description as od, offered_restart, well_known_classes as w,
};
use mt_core::{AllocationClass, Oop, Tag};
use mt_heap::{AllocRequest, Heap};
use mt_interp::offers::{RECORD_CUT, RECORD_ROWS};
use mt_interp::{Interpreter, declarations};
use mt_process::Process;

use crate::carry::attempt;
use crate::children::described_again;
use crate::failure::{Attempt, Encoder, Exhausted, Kind, encode_one, reporting, reporting_check};
use crate::projection::Descriptions;
use crate::support::{Pins, is_nil, is_well_known, rt_slot, small, sym, symbol_is};

/// The restarts of an offer as its description holds them: handles in the caller's pins.
pub(crate) struct Restarts {
    /// The read-only Array of the rows.
    rows: usize,
    /// Whether a restart was left out or a report text cut.
    truncated: bool,
}

/// An offer that was described: handles in the caller's pins.
pub(crate) struct Described {
    pub(crate) description: usize,
    /// Its summary, not finished: its causes are unset, and it can still be written.
    pub(crate) summary: usize,
}

/// The rows of the restarts that the record behind `record` lists; `Exhausted` for the record of an
/// offer that could not be recorded, too.
pub(crate) fn restarts(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    pins: &Pins,
    encoder: &mut Encoder<'_>,
    record: usize,
) -> Attempt<Restarts> {
    let source = pins.get(interp, record);
    if source == interp.true_object() {
        return Ok(Err(Exhausted));
    }
    let mut truncated = rt_slot(heap, source, RECORD_CUT)? == interp.true_object();
    let count = (heap.len(source) - RECORD_ROWS) / offered_restart::LENGTH;
    let mut rows = Vec::with_capacity(count);
    for k in 0..count {
        let first = RECORD_ROWS + k * offered_restart::LENGTH;
        let row = attempt!(restart(
            interp,
            heap,
            process,
            pins,
            encoder,
            (record, first),
            &mut truncated
        ));
        rows.push(row);
    }
    let rows = attempt!(read_only(interp, heap, process, pins, encoder, &rows));
    Ok(Ok(Restarts { rows, truncated }))
}

/// The row of one restart: a copy of the [`offered_restart`] elements from `first` in the object
/// behind `source`.
fn restart(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    pins: &Pins,
    encoder: &mut Encoder<'_>,
    (source, first): (usize, usize),
    truncated: &mut bool,
) -> Attempt<usize> {
    let element = |interp: &Interpreter, heap: &Heap, index: usize| {
        rt_slot(heap, pins.get(interp, source), first + index)
    };
    let name = element(interp, heap, offered_restart::NAME)?;
    let name = attempt!(kept(interp, heap, process, pins, encoder, name));
    let report = element(interp, heap, offered_restart::REPORT)?;
    let report = if is_nil(interp, report) {
        report
    } else {
        attempt!(encoder.encode_text(interp, heap, process, report, truncated))
            .unwrap_or(interp.nil())
    };
    let report = pins.hold(interp, report);
    let standard = element(interp, heap, offered_restart::STANDARD)?;
    let standard = pins.hold(interp, standard);
    let mut declaration = element(interp, heap, offered_restart::DECLARATION)?;
    // The record names the kind of the resumption value alone.
    if is_well_known(interp, heap, declaration, w::SYMBOL) {
        let declared = declarations::of_resumption(interp, heap, process, declaration);
        declaration = attempt!(reporting(declared));
    }
    let declaration = attempt!(kept(interp, heap, process, pins, encoder, declaration));
    let row = [name, report, declaration, standard];
    read_only(interp, heap, process, pins, encoder, &row)
}

/// `value`, a completed value, as the description holds it: what establishes a restart has checked its
/// name and its declaration (`Interpreter::establish_restart`), and [`Encoder::carry`] passes on as it is
/// whatever is no value. Without room for it there is no description: a part of a restart is not
/// left out.
fn kept(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    pins: &Pins,
    encoder: &mut Encoder<'_>,
    value: Oop,
) -> Attempt<usize> {
    Ok(
        match attempt!(encoder.carry(interp, heap, process, value)) {
            Ok(value) => Ok(pins.hold(interp, value)),
            Err(_) => Err(Exhausted),
        },
    )
}

/// A read-only Array of what is behind `elements`.
fn read_only(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    pins: &Pins,
    encoder: &Encoder<'_>,
    elements: &[usize],
) -> Attempt<usize> {
    let array = attempt!(encoder.array(interp, heap, process, elements.len()));
    for (index, &element) in elements.iter().enumerate() {
        let element = pins.get(interp, element);
        encoder.placement().fill(heap, array, index, element)?;
    }
    heap.set_tag(array, Tag::VALUE);
    Ok(Ok(pins.hold(interp, array)))
}

/// Describes the offer of `restarts` that lapses with the exception behind `exception`: nobody
/// answered it.
pub(crate) fn describe(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    pins: &Pins,
    encoder: &mut Encoder<'_>,
    exception: usize,
    restarts: &Restarts,
) -> Attempt<Described> {
    let source = pins.get(interp, exception);
    let summary = encoder.for_summary(interp, |encoder, interp| {
        encode_one(interp, heap, process, encoder, source)
    });
    let summary = attempt!(summary).0;
    let summary = pins.hold(interp, summary);
    let disposition = sym(interp, heap, process, "unanswered")?;
    let disposition = pins.hold(interp, disposition);
    let position =
        (process.invocation).map_or(interp.nil(), |(_, position)| small(i64::from(position) + 1));
    let origin = mt_core::Pid(encoder.limits.origin.unwrap_or(process.pid));
    let slots = [
        (od::ORIGIN, small(origin.as_small())),
        (od::POSITION, position),
        (
            od::AT_ABORT_BOUNDARY,
            interp.boolean(matches!(encoder.recipient, Recipient::AbortBoundary { .. })),
        ),
        (od::TRUNCATED, interp.boolean(restarts.truncated)),
    ];
    let slots = slots.map(|(slot, value)| (slot, pins.hold(interp, value)));
    let parts = [
        (od::SUMMARY, summary),
        (od::ROWS, restarts.rows),
        (od::DISPOSITION, disposition),
    ];
    let description = attempt!(build(
        interp,
        heap,
        process,
        pins,
        encoder,
        slots.into_iter().chain(parts)
    ));
    Ok(Ok(Described {
        description,
        summary,
    }))
}

/// A fresh `OfferDescription` of the slots in `parts`, with an identity of its own.
fn build(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    pins: &Pins,
    encoder: &Encoder<'_>,
    parts: impl Iterator<Item = (usize, usize)>,
) -> Attempt<usize> {
    let identity = attempt!(read_only(interp, heap, process, pins, encoder, &[]));
    let class = interp.require_class(w::OFFER_DESCRIPTION)?;
    if let Err(e) = reporting_check() {
        return Ok(Err(e));
    }
    let placement = encoder.placement();
    let request =
        AllocRequest::pointers(class, od::SLOT_COUNT).in_class(AllocationClass::Reporting);
    let request = attempt!(reporting(placement.request(interp, process, request)));
    let description = attempt!(reporting(interp.alloc(heap, process, request)));
    for (slot, part) in parts.chain([(od::IDENTITY, identity)]) {
        placement.fill(heap, description, slot, pins.get(interp, part))?;
    }
    heap.set_tag(description, Tag::VALUE);
    Ok(Ok(pins.hold(interp, description)))
}

/// The lapsed offer behind `offer`, or the mark of an omitted one or `nil`, for another description that
/// holds it: one that is made again of the description it comes from (the module `children`), or that of
/// a cause. It is the offer itself where the recipient may have it, else another description of it.
pub(crate) fn again(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    encoder: &mut Encoder<'_>,
    offer: usize,
) -> Attempt<Oop> {
    let pins = Pins::open(interp);
    let made = (|| -> Attempt<Oop> {
        let held = pins.get(interp, offer);
        if !is_well_known(interp, heap, held, w::OFFER_DESCRIPTION)
            || encoder.admissible(interp, heap, held)
        {
            return Ok(Ok(held));
        }
        let slot = |interp: &Interpreter, heap: &Heap, index: usize| {
            rt_slot(heap, pins.get(interp, offer), index)
        };
        let source = pins.hold(interp, slot(interp, heap, od::ROWS)?);
        let mut truncated = slot(interp, heap, od::TRUNCATED)? == interp.true_object();
        let mut rows = Vec::new();
        for index in 0..heap.len(pins.get(interp, source)) {
            let row = rt_slot(heap, pins.get(interp, source), index)?;
            let row = (pins.hold(interp, row), 0);
            let cut = &mut truncated;
            rows.push(attempt!(restart(
                interp, heap, process, &pins, encoder, row, cut
            )));
        }
        let rows = attempt!(read_only(interp, heap, process, &pins, encoder, &rows));
        let summary = pins.hold(interp, slot(interp, heap, od::SUMMARY)?);
        let summary = attempt!(encoder.for_summary(interp, |encoder, interp| {
            described_again(interp, heap, process, encoder, summary)
        }));
        let summary = pins.hold(interp, summary);
        let causes = attempt!(read_only(interp, heap, process, &pins, encoder, &[]));
        let (copy, causes) = (pins.get(interp, summary), pins.get(interp, causes));
        encoder.placement().fill(heap, copy, fd::CAUSES, causes)?;
        heap.set_tag(copy, Tag::VALUE);
        let mut parts = vec![(od::ROWS, rows), (od::SUMMARY, summary)];
        let truncated = interp.boolean(truncated);
        parts.push((od::TRUNCATED, pins.hold(interp, truncated)));
        for index in [
            od::ORIGIN,
            od::POSITION,
            od::DISPOSITION,
            od::AT_ABORT_BOUNDARY,
        ] {
            let value = slot(interp, heap, index)?;
            parts.push((index, pins.hold(interp, value)));
        }
        let parts = parts.into_iter();
        let copy = attempt!(build(interp, heap, process, &pins, encoder, parts));
        Ok(Ok(pins.get(interp, copy)))
    })();
    pins.release(interp);
    match made {
        // The offer alone is missing then, and the description says so.
        Ok(Err(Exhausted)) => Ok(Ok(interp.true_object())),
        made => made,
    }
}

/// What a summary holds in the place of `value`, which may not be in it: the alternative that the
/// schema of `field` — the schema, the field's name and its kind — declares for it (§19.12.3), for an
/// `#optional` one its absence. `None` without one, and where the alternative does not fit either.
pub(crate) fn alternative(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    encoder: &mut Encoder<'_>,
    field: (Oop, Oop, Option<Kind>),
    value: Option<Oop>,
) -> Attempt<Option<Oop>> {
    let (schema, name, kind) = field;
    let declared = rt_slot(heap, schema, es::SUMMARY)?;
    let mut alternative = None;
    if !is_nil(interp, declared) {
        for index in 0..heap.len(declared) {
            let pair = rt_slot(heap, declared, index)?;
            if rt_slot(heap, pair, 0)? == name {
                alternative = Some(rt_slot(heap, pair, 1)?);
            }
        }
    }
    match (alternative, value) {
        (Some(symbol), Some(value)) if symbol_is(heap, symbol, b"typeTag") => {
            let class = interp.class_of(heap, value)?;
            let tag = rt_slot(heap, class, class_object::NAME)?;
            Ok(Ok(attempt!(encoder.carry(interp, heap, process, tag)).ok()))
        }
        (Some(symbol), _) if symbol_is(heap, symbol, b"absent") => Ok(Ok(Some(interp.nil()))),
        (None, _) if kind == Some(Kind::Optional) => Ok(Ok(Some(interp.nil()))),
        _ => Ok(Ok(None)),
    }
}

impl Encoder<'_> {
    /// Runs `encode` with this encoder judging for a summary. What was made of an object for the
    /// failure's recipient is of no use to the summary, nor the other way round, so both start
    /// without known descriptions of objects; the payload they count in is one.
    fn for_summary<T>(
        &mut self,
        interp: &mut Interpreter,
        encode: impl FnOnce(&mut Self, &mut Interpreter) -> T,
    ) -> T {
        self.forget_descriptions(interp);
        let mode = std::mem::replace(&mut self.mode, Mode::Summary);
        let encoded = encode(self, interp);
        self.mode = mode;
        self.forget_descriptions(interp);
        encoded
    }

    fn forget_descriptions(&mut self, interp: &mut Interpreter) {
        let known = interp.known_classes().copied();
        let exported = interp.exported_mut();
        exported.described.begin(known);
        exported.made.clear();
        self.descriptions = Descriptions::default();
    }
}
