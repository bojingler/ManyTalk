//! The trusted failure encoder and its deliveries (§19.2–19.11, §27.6.4, §33.3; ADR-011 F):
//! [`encode`] turns an exception into a read-only `FailureDescription`
//! (`mt_core::layout::failure_description`) through its class's escape schema, and
//! [`reconstruct`] turns a typed description back into a fresh, non-resumable exception of the
//! declared class.
//!
//! # Encoding (F.2)
//!
//! `encode` reads the exception's class object's `DESCRIPTOR` slot: an `ExceptionEscapeSchema`
//! of exactly that class (not inherited, §19.11.2; F-34.3-174) or `nil`. Every declared field is
//! read by position through trusted slot access — no accessor, printer, serializer, equality or
//! hash method runs (§19.11.5; F-34.3-175) — and checked against its representation kind:
//!
//! | Kind | Accepted | Encoded as |
//! |---|---|---|
//! | `#scalar` | an immediate, `nil`/`true`/`false`, a `Float`, `LargeInteger` or `Fraction` | itself |
//! | `#immutableText` | a completed `String` or `Symbol` | itself, or a copy cut to `text_bytes` with `TRUNCATED` |
//! | `#immutableBytes` | a completed `ByteArray` | itself |
//! | `#completedValue` | a completed value whose embedded identity references pass the boundary engine for the recipient | itself (F-34.3-179) |
//! | `#survivingReference` | any reference passing the boundary engine for the recipient | itself |
//! | `#optional` | `nil` or any of the above | as such |
//! | `#boundedSequence` | a read-only Array or value sequence whose elements are each admissible under one of the above | a fresh read-only Array, cut to `sequence_len` with `TRUNCATED` |
//!
//! `nil` — an unset field — is a completed value and admissible under every kind.
//!
//! An omitted field (the schema's `#omitting`) is not read, and `OMITTED` records that the
//! description is incomplete (F-34.3-178). A field violating its kind makes the export fall back
//! to **descriptive delivery** of the same tag with the offending field omitted and `OMITTED`
//! set — never a silently unfaithful typed description (§19.8, §19.11.6). A class without a
//! schema is delivered descriptively with `TAG := class name` and no payload (§33.3). The
//! `cause` chain (`exception_object::CAUSE`) is encoded into `CAUSES` — one description per
//! cause, each through its own schema or descriptively — up to the schema's `causalLimit`
//! (default [`Limits::causal_depth`]); a longer chain or a cycle (cut by identity) sets
//! `TRUNCATED` (F-34.3-183).
//!
//! Every allocation carries `AllocationClass::Reporting`; when one fails (or the fault hook
//! `DuringFailureEncoding` fires) the result is [`Encoded::Minimal`] with reason
//! `EncodingExhaustion`, a [`MinimalFailure`] that packs into a SmallInteger so a handle's
//! `OUTCOME` slot can carry it without allocating (§27.6.4).
//!
//! Tag identity: `TAG` is the schema's `tagName` **and** `SCHEMA` is the schema object, which
//! *is* the nominal tag (§19.11.2): two schemas with the same `tagName` differ under `==`
//! (F-34.3-173).
//!
//! # Reconstruction (F.3)
//!
//! A `#typed` description reconstructs a fresh instance of the schema's class by raw allocation
//! in the observer's region (`basicNew`-equivalent; no `new`, no `initialize`, F-34.3-176), with
//! the decoded fields and the omission defaults installed by position, `signalContext` `nil`
//! (F-34.3-185), and the instance recorded as non-resumable
//! (`Interpreter::mark_non_resumable`), so that `exceptionResume` on it signals
//! `ProtectedSemanticsError`. A `#descriptive` or `#minimal` description is answered as data for
//! the caller to wrap in `IndependentFailure` (F-34.3-182).
//!
//! # Rooting
//!
//! The encoder allocates while it holds oops; every oop it keeps across an allocation lives in
//! the interpreter's pinned set through `Pins` handles (`support.rs`) and is re-read after each
//! allocation.

use mt_authority::boundary::{self, Mode, Recipient};
use mt_authority::{Access, resolve};
use mt_core::layout::{
    class_object, exception_escape_schema as es, exception_object, failure_description as fd,
    well_known_classes as w,
};
use mt_core::{AllocationClass, Branch, FaultOperation, InjectionPoint, Oop, Tag};
use mt_heap::{AllocRequest, Heap};
use mt_interp::{Interpreter, PrimCall, VmError};
use mt_process::Process;

use crate::support::{
    Out, Pins, array_class, fail, is_kind_of, is_nil, is_well_known, ret, rt_int, rt_set_slot,
    rt_slot, slot_index_of, small, sym, symbol_is,
};

/// The bounds of one export (ADR-011 F.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Causes encoded into `CAUSES` when the schema declares no `causalLimit`.
    pub causal_depth: u8,
    /// Bytes of `#immutableText` kept before the text is cut and `TRUNCATED` set.
    pub text_bytes: usize,
    /// Elements of a `#boundedSequence` kept before the sequence is cut.
    pub sequence_len: usize,
    /// Field and element values one description may carry before the rest is omitted.
    pub payload_nodes: usize,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            causal_depth: 16,
            text_bytes: 4096,
            sequence_len: 1024,
            payload_nodes: 4096,
        }
    }
}

/// The §27.6.4 reasons of a minimal failure (ADR-011 C.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Reason {
    /// Application allocation failed.
    ApplicationExhaustion = 0,
    /// Admission bookkeeping failed.
    AdmissionExhaustion = 1,
    /// The failure description could not be allocated.
    EncodingExhaustion = 2,
    /// The typed reconstruction could not be allocated.
    ReconstructionExhaustion = 3,
    /// A transfer result could not be assembled.
    ResultAssemblyExhaustion = 4,
    /// A cleanup failed and no detail could be kept.
    CleanupFailureNoDetail = 5,
    /// The virtual machine faulted.
    VmFault = 6,
}

impl Reason {
    /// The corpus Symbol naming the reason (`FailureDescription >> reason`).
    pub const fn symbol(self) -> &'static str {
        match self {
            Reason::ApplicationExhaustion => "applicationExhaustion",
            Reason::AdmissionExhaustion => "admissionExhaustion",
            Reason::EncodingExhaustion => "encodingExhaustion",
            Reason::ReconstructionExhaustion => "reconstructionExhaustion",
            Reason::ResultAssemblyExhaustion => "resultAssemblyExhaustion",
            Reason::CleanupFailureNoDetail => "cleanupFailureNoDetail",
            Reason::VmFault => "vmFault",
        }
    }

    const fn from_u8(v: u8) -> Option<Reason> {
        Some(match v {
            0 => Reason::ApplicationExhaustion,
            1 => Reason::AdmissionExhaustion,
            2 => Reason::EncodingExhaustion,
            3 => Reason::ReconstructionExhaustion,
            4 => Reason::ResultAssemblyExhaustion,
            5 => Reason::CleanupFailureNoDetail,
            6 => Reason::VmFault,
            _ => return None,
        })
    }
}

/// The no-allocation failure record of §27.6.4 (ADR-011 C.3). **Stand-in for
/// `mt_ledger::MinimalFailure`**, which arrives with the ledger records of WS-A; the merge
/// replaces this definition by `pub use mt_ledger::MinimalFailure` with the same fields. It
/// packs into 56 bits ([`MinimalFailure::pack`]) so a SmallInteger carries it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MinimalFailure {
    /// The outcome category: 1 failed, 2 cancelled.
    pub category: u8,
    /// The [`Reason`] code.
    pub reason: u8,
    /// [`MinimalFailure::CANCEL_INCORPORATED`], [`MinimalFailure::DETAIL_OMITTED`],
    /// [`MinimalFailure::MORE_FAILURES`].
    pub flags: u8,
    /// Padding.
    pub _pad: u8,
    /// The origin code (the failing process's pid).
    pub origin: u32,
    /// A position or count for diagnostics; not packed.
    pub position: u64,
}

impl MinimalFailure {
    /// A cancellation request was incorporated into the failure.
    pub const CANCEL_INCORPORATED: u8 = 1;
    /// Detail was omitted (always set by the encoder's fallback).
    pub const DETAIL_OMITTED: u8 = 2;
    /// Further failures occurred.
    pub const MORE_FAILURES: u8 = 4;
    /// The category of a failed outcome.
    pub const CATEGORY_FAILED: u8 = 1;

    /// A minimal failed outcome with `reason` from `origin`.
    pub const fn failed(reason: Reason, origin: u32) -> MinimalFailure {
        MinimalFailure {
            category: Self::CATEGORY_FAILED,
            reason: reason as u8,
            flags: Self::DETAIL_OMITTED,
            _pad: 0,
            origin,
            position: 0,
        }
    }

    /// The 56-bit SmallInteger payload: `category | reason << 8 | flags << 16 | origin << 24`.
    pub const fn pack(self) -> i64 {
        (self.category as i64)
            | (self.reason as i64) << 8
            | (self.flags as i64) << 16
            | (self.origin as i64) << 24
    }

    /// The record a [`pack`](Self::pack)ed word denotes; `None` for a negative or oversized
    /// word.
    pub const fn unpack(word: i64) -> Option<MinimalFailure> {
        if word < 0 || word >> 56 != 0 {
            return None;
        }
        Some(MinimalFailure {
            category: (word & 0xFF) as u8,
            reason: ((word >> 8) & 0xFF) as u8,
            flags: ((word >> 16) & 0xFF) as u8,
            _pad: 0,
            origin: ((word >> 24) & 0xFFFF_FFFF) as u32,
            position: 0,
        })
    }

    /// The decoded reason.
    pub const fn reason(self) -> Option<Reason> {
        Reason::from_u8(self.reason)
    }
}

/// What [`encode`] produced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoded {
    /// A `FailureDescription` (tag `VALUE`).
    Description(Oop),
    /// The description could not be allocated: the no-allocation record.
    Minimal(MinimalFailure),
}

/// What [`reconstruct`] produced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reconstructed {
    /// A fresh, non-resumable exception of the schema's class.
    Typed(Oop),
    /// The description itself: delivery is descriptive or minimal.
    Descriptive(Oop),
}

/// The representation kinds of §19.11.4.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Scalar,
    ImmutableText,
    ImmutableBytes,
    CompletedValue,
    SurvivingReference,
    Optional,
    BoundedSequence,
}

impl Kind {
    fn parse(heap: &Heap, symbol: Oop) -> Option<Kind> {
        let name = (symbol.is_reference() && heap.format(symbol) == mt_core::Format::Bytes)
            .then(|| heap.bytes(symbol))?;
        Some(match name {
            b"scalar" => Kind::Scalar,
            b"immutableText" => Kind::ImmutableText,
            b"immutableBytes" => Kind::ImmutableBytes,
            b"completedValue" => Kind::CompletedValue,
            b"survivingReference" => Kind::SurvivingReference,
            b"optional" => Kind::Optional,
            b"boundedSequence" => Kind::BoundedSequence,
            _ => return None,
        })
    }
}

/// Allocation failure of a Reporting-class object.
struct Exhausted;

/// `Ok(Ok(v))` success, `Ok(Err(Exhausted))` a Reporting allocation failed, `Err` a broken
/// layout.
type Attempt<T> = Result<Result<T, Exhausted>, VmError>;

/// The bounds and the recipient of one export.
struct Encoder<'a> {
    recipient: Recipient,
    limits: &'a Limits,
    nodes: usize,
}

impl Encoder<'_> {
    fn admissible(&self, interp: &Interpreter, heap: &Heap, value: Oop) -> bool {
        boundary::validate(
            heap,
            &interp.authority,
            interp.authority.boundary_kinds(),
            value,
            self.recipient,
            Mode::RepeatedSharing,
        )
        .is_ok()
    }

    fn is_scalar(&self, interp: &Interpreter, heap: &Heap, value: Oop) -> bool {
        if !value.is_reference() {
            return true;
        }
        if is_nil(interp, value) || value == interp.true_object() || value == interp.false_object()
        {
            return true;
        }
        heap.is_completed(value)
            && [w::FLOAT, w::LARGE_INTEGER, w::FRACTION]
                .iter()
                .any(|&p| is_well_known(interp, heap, value, p))
    }

    fn is_text(&self, interp: &Interpreter, heap: &Heap, value: Oop) -> bool {
        value.is_reference()
            && heap.is_completed(value)
            && (is_well_known(interp, heap, value, w::STRING)
                || is_well_known(interp, heap, value, w::SYMBOL))
    }

    fn is_bytes(&self, interp: &Interpreter, heap: &Heap, value: Oop) -> bool {
        value.is_reference()
            && heap.is_completed(value)
            && is_well_known(interp, heap, value, w::BYTE_ARRAY)
    }

    fn is_completed_value(&self, interp: &Interpreter, heap: &Heap, value: Oop) -> bool {
        if !value.is_reference() {
            return true;
        }
        heap.branch(value) == Branch::Value
            && heap.is_completed(value)
            && self.admissible(interp, heap, value)
    }

    /// Whether `value` is admissible under one of the element kinds (the `#optional` and
    /// `#boundedSequence` element rule).
    fn is_any(&self, interp: &Interpreter, heap: &Heap, value: Oop) -> bool {
        self.is_scalar(interp, heap, value)
            || self.is_text(interp, heap, value)
            || self.is_bytes(interp, heap, value)
            || self.is_completed_value(interp, heap, value)
            || (value.is_reference() && self.admissible(interp, heap, value))
    }

    /// Encodes one field value under `kind`: `Some(encoded)`, or `None` for a kind violation.
    /// `truncated` is set when text or a sequence was cut.
    fn encode_value(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        value: Oop,
        kind: Kind,
        truncated: &mut bool,
    ) -> Attempt<Option<Oop>> {
        self.nodes += 1;
        if self.nodes > self.limits.payload_nodes {
            return Ok(Ok(None));
        }
        // An unset field is `nil`, a completed value admissible under every kind.
        if is_nil(interp, value) {
            return Ok(Ok(Some(value)));
        }
        let ok = match kind {
            Kind::Scalar => self.is_scalar(interp, heap, value),
            Kind::ImmutableText => {
                if !self.is_text(interp, heap, value) {
                    return Ok(Ok(None));
                }
                return self.encode_text(interp, heap, process, value, truncated);
            }
            Kind::ImmutableBytes => self.is_bytes(interp, heap, value),
            Kind::CompletedValue => self.is_completed_value(interp, heap, value),
            Kind::SurvivingReference => {
                value.is_reference() && self.admissible(interp, heap, value)
            }
            Kind::Optional => is_nil(interp, value) || self.is_any(interp, heap, value),
            Kind::BoundedSequence => {
                return self.encode_sequence(interp, heap, process, value, truncated);
            }
        };
        Ok(Ok(ok.then_some(value)))
    }

    /// A completed text: itself, or a fresh copy cut to `text_bytes` on a character boundary.
    fn encode_text(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        text: Oop,
        truncated: &mut bool,
    ) -> Attempt<Option<Oop>> {
        let bytes = heap.bytes(text);
        if bytes.len() <= self.limits.text_bytes {
            return Ok(Ok(Some(text)));
        }
        let mut end = self.limits.text_bytes;
        while end > 0 && std::str::from_utf8(&bytes[..end]).is_err() {
            end -= 1;
        }
        let cut = String::from_utf8_lossy(&bytes[..end]).into_owned();
        *truncated = true;
        match interp.new_string(heap, process, &cut) {
            Ok(fresh) => Ok(Ok(Some(fresh))),
            Err(VmError::Allocation(_)) => Ok(Err(Exhausted)),
            Err(e) => Err(e),
        }
    }

    /// A read-only sequence of admissible elements: a fresh read-only Array of at most
    /// `sequence_len` of them.
    fn encode_sequence(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        sequence: Oop,
        truncated: &mut bool,
    ) -> Attempt<Option<Oop>> {
        // A read-only identity Array or a completed pointer value: never a mutable collection.
        if !sequence.is_reference()
            || !heap.format(sequence).holds_oops()
            || heap.tag(sequence) != Tag::VALUE
        {
            return Ok(Ok(None));
        }
        let len = heap.len(sequence);
        let kept = len.min(self.limits.sequence_len);
        for i in 0..kept {
            let element = heap.slot(sequence, i);
            if !self.is_any(interp, heap, element) {
                return Ok(Ok(None));
            }
        }
        if kept < len {
            *truncated = true;
        }
        self.nodes += kept;
        let pins = Pins::open(interp);
        let source = pins.hold(interp, sequence);
        let result = match reporting_array(interp, heap, process, kept) {
            Ok(Ok(copy)) => {
                let source = pins.get(interp, source);
                for i in 0..kept {
                    let element = heap.slot(source, i);
                    rt_set_slot(heap, copy, i, element)?;
                }
                heap.set_tag(copy, Tag::VALUE);
                Ok(Ok(Some(copy)))
            }
            Ok(Err(e)) => Ok(Err(e)),
            Err(e) => Err(e),
        };
        pins.release(interp);
        result
    }
}

/// A fresh Array of `len` nils allocated with `AllocationClass::Reporting` in the process's
/// region.
fn reporting_array(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    len: usize,
) -> Attempt<Oop> {
    let class = array_class(interp)?;
    let tag = interp.alloc_tag(process);
    match interp.alloc(
        heap,
        process,
        AllocRequest::pointers(class, len)
            .with_tag(tag)
            .in_class(AllocationClass::Reporting),
    ) {
        Ok(oop) => Ok(Ok(oop)),
        Err(VmError::Allocation(_)) => Ok(Err(Exhausted)),
        Err(e) => Err(e),
    }
}

/// The escape schema of exactly `class` (a class object), or `None` (§19.11.2).
fn schema_of(interp: &Interpreter, heap: &Heap, class: Oop) -> Result<Option<Oop>, VmError> {
    let descriptor = rt_slot(heap, class, class_object::DESCRIPTOR)?;
    if is_nil(interp, descriptor) {
        return Ok(None);
    }
    let Some(schema_class) = interp.global_class(heap, "ExceptionEscapeSchema") else {
        return Ok(None);
    };
    if heap.class_index_of(descriptor) != Some(schema_class)
        || heap.len(descriptor) < es::SLOT_COUNT
    {
        return Ok(None);
    }
    Ok(Some(descriptor))
}

/// The number of named slots of instances of `class` (a class object), from its format.
fn named_slot_count(heap: &Heap, class: Oop) -> Result<usize, VmError> {
    let format = rt_int(heap, class, class_object::FORMAT)?;
    Ok(class_object::decode(format).map_or(0, |(_, named)| named as usize))
}

/// Encodes `exception` for `recipient` (ADR-011 F.2). `Ok(Encoded::Minimal)` when a Reporting
/// allocation fails or the fault hook fires; `Err` for a broken layout.
pub fn encode(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    exception: Oop,
    recipient: Recipient,
    limits: &Limits,
) -> Result<Encoded, VmError> {
    let minimal = Encoded::Minimal(MinimalFailure::failed(
        Reason::EncodingExhaustion,
        process.pid,
    ));
    if mt_ledger::check(
        InjectionPoint::DuringFailureEncoding,
        AllocationClass::Reporting,
        FaultOperation::FailureEncode,
    )
    .is_err()
    {
        return Ok(minimal);
    }
    let pins = Pins::open(interp);
    // The chain: the exception, then its causes in order, cut by identity and by the limit.
    // Handles of the chain members (`seen`) and of their descriptions.
    let mut seen: Vec<usize> = Vec::new();
    let mut descriptions: Vec<usize> = Vec::new();
    let mut chain_truncated = false;
    let mut outcome: Attempt<()> = Ok(Ok(()));
    let mut current = pins.hold(interp, exception);
    let mut depth_limit: usize = usize::from(limits.causal_depth);
    let mut position = 0usize;
    loop {
        let current_oop = pins.get(interp, current);
        if seen.iter().any(|&h| pins.get(interp, h) == current_oop) {
            chain_truncated = true;
            break;
        }
        seen.push(current);
        let mut encoder = Encoder {
            recipient,
            limits,
            nodes: 0,
        };
        match encode_one(interp, heap, process, &mut encoder, current_oop) {
            Ok(Ok((description, causal_limit))) => {
                if position == 0 {
                    depth_limit = causal_limit.unwrap_or(depth_limit);
                }
                descriptions.push(pins.hold(interp, description));
            }
            Ok(Err(e)) => {
                outcome = Ok(Err(e));
                break;
            }
            Err(e) => {
                outcome = Err(e);
                break;
            }
        }
        let current_oop = pins.get(interp, current);
        let class = interp.class_of(heap, current_oop)?;
        let cause = if named_slot_count(heap, class)? > exception_object::CAUSE {
            rt_slot(heap, current_oop, exception_object::CAUSE)?
        } else {
            interp.nil()
        };
        if is_nil(interp, cause) || !cause.is_reference() {
            break;
        }
        if position >= depth_limit {
            chain_truncated = true;
            break;
        }
        position += 1;
        current = pins.hold(interp, cause);
    }
    let result = match outcome {
        Ok(Ok(())) => finish_chain(interp, heap, process, &pins, &descriptions, chain_truncated)
            .map(|r| r.map_or(minimal, Encoded::Description)),
        Ok(Err(Exhausted)) => Ok(minimal),
        Err(e) => Err(e),
    };
    pins.release(interp);
    result
}

/// Installs the root's `CAUSES` array (the descriptions of the causes in order), gives every
/// cause an empty `CAUSES` (the chain is flat: one description per link) and freezes all of
/// them. `Ok(None)` when a Reporting allocation failed.
fn finish_chain(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    pins: &Pins,
    descriptions: &[usize],
    chain_truncated: bool,
) -> Result<Option<Oop>, VmError> {
    let count = descriptions.len() - 1;
    let Ok(causes) = reporting_array(interp, heap, process, count)? else {
        return Ok(None);
    };
    let causes_h = pins.hold(interp, causes);
    let Ok(empty) = reporting_array(interp, heap, process, 0)? else {
        return Ok(None);
    };
    heap.set_tag(empty, Tag::VALUE);
    let causes = pins.get(interp, causes_h);
    for (k, &handle) in descriptions.iter().skip(1).enumerate() {
        let d = pins.get(interp, handle);
        rt_set_slot(heap, causes, k, d)?;
        rt_set_slot(heap, d, fd::CAUSES, empty)?;
    }
    heap.set_tag(causes, Tag::VALUE);
    let root = pins.get(interp, descriptions[0]);
    rt_set_slot(heap, root, fd::CAUSES, causes)?;
    if chain_truncated {
        rt_set_slot(heap, root, fd::TRUNCATED, interp.true_object())?;
    }
    for &handle in descriptions {
        let d = pins.get(interp, handle);
        heap.set_tag(d, Tag::VALUE);
    }
    Ok(Some(root))
}

/// A description under construction: every oop as a [`Pins`] handle of the frame of
/// [`encode_one`], so that allocations in between cannot stale it.
struct Draft {
    tag: usize,
    schema: Option<usize>,
    class_name: usize,
    typed: bool,
    message_text: Option<usize>,
    /// `(name, encoded value)` handle pairs.
    fields: Vec<(usize, usize)>,
    omitted: bool,
    truncated: bool,
}

/// Encodes one exception of the chain into an unfrozen description whose `CAUSES` slot is `nil`
/// (the caller fills the root's). Answers the description and the schema's causal limit.
fn encode_one(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    encoder: &mut Encoder<'_>,
    exception: Oop,
) -> Attempt<(Oop, Option<usize>)> {
    let class = interp.class_of(heap, exception)?;
    let class_name = rt_slot(heap, class, class_object::NAME)?;
    let schema = schema_of(interp, heap, class)?;
    let named_slots = named_slot_count(heap, class)?;
    let pins = Pins::open(interp);
    let exception_h = pins.hold(interp, exception);
    let class_h = pins.hold(interp, class);
    let class_name_h = pins.hold(interp, class_name);
    let schema_h = schema.map(|s| pins.hold(interp, s));
    let mut draft = Draft {
        tag: class_name_h,
        schema: schema_h,
        class_name: class_name_h,
        typed: false,
        message_text: None,
        fields: Vec::new(),
        omitted: false,
        truncated: false,
    };
    let mut causal_limit = None;
    let filled: Attempt<()> = (|| {
        // `messageText` by position (slot 0 of every Exception): the description's own copy.
        if named_slots > exception_object::MESSAGE_TEXT {
            let text = rt_slot(heap, exception, exception_object::MESSAGE_TEXT)?;
            if encoder.is_text(interp, heap, text) {
                match encoder.encode_text(interp, heap, process, text, &mut draft.truncated)? {
                    Ok(Some(encoded)) => draft.message_text = Some(pins.hold(interp, encoded)),
                    Ok(None) => {}
                    Err(e) => return Ok(Err(e)),
                }
            }
        }
        let Some(schema_h) = schema_h else {
            return Ok(Ok(()));
        };
        let schema = pins.get(interp, schema_h);
        draft.tag = pins.hold(interp, rt_slot(heap, schema, es::TAG_NAME)?);
        let delivery = rt_slot(heap, schema, es::DELIVERY)?;
        draft.typed = symbol_is(heap, delivery, b"typed");
        if let Some(limit) = rt_slot(heap, schema, es::CAUSAL_LIMIT)?.small_integer_value() {
            causal_limit = usize::try_from(limit).ok();
        }
        // Declared omissions: not read; the description records that it is incomplete.
        let omissions = rt_slot(heap, schema, es::OMISSIONS)?;
        if !is_nil(interp, omissions) {
            for i in 0..heap.len(omissions) {
                let pair = rt_slot(heap, omissions, i)?;
                let name = rt_slot(heap, pair, 0)?;
                if !(symbol_is(heap, name, b"signalContext") || symbol_is(heap, name, b"cause")) {
                    draft.omitted = true;
                }
            }
        }
        // Declared fields, by position.
        let count = {
            let fields = rt_slot(heap, schema, es::FIELDS)?;
            if is_nil(interp, fields) {
                0
            } else {
                heap.len(fields)
            }
        };
        for i in 0..count {
            let schema = pins.get(interp, schema_h);
            let fields = rt_slot(heap, schema, es::FIELDS)?;
            let pair = rt_slot(heap, fields, i)?;
            let name = rt_slot(heap, pair, 0)?;
            let kind = rt_slot(heap, pair, 1)?;
            let class = pins.get(interp, class_h);
            let exception = pins.get(interp, exception_h);
            let Some(kind) = Kind::parse(heap, kind) else {
                draft.omitted = true;
                draft.typed = false;
                continue;
            };
            let Some(slot) = slot_index_of(interp, heap, class, name)? else {
                draft.omitted = true;
                draft.typed = false;
                continue;
            };
            if slot >= named_slots {
                draft.omitted = true;
                draft.typed = false;
                continue;
            }
            let value = rt_slot(heap, exception, slot)?;
            let name_h = pins.hold(interp, name);
            match encoder.encode_value(interp, heap, process, value, kind, &mut draft.truncated)? {
                Ok(Some(encoded)) => {
                    let value_h = pins.hold(interp, encoded);
                    draft.fields.push((name_h, value_h));
                }
                Ok(None) => {
                    // A violation: descriptive fallback with the field omitted (§19.11.6).
                    draft.omitted = true;
                    draft.typed = false;
                }
                Err(e) => return Ok(Err(e)),
            }
        }
        Ok(Ok(()))
    })();
    let result = match filled {
        Ok(Ok(())) => build_description(interp, heap, process, &pins, &draft),
        Ok(Err(e)) => Ok(Err(e)),
        Err(e) => Err(e),
    };
    pins.release(interp);
    match result {
        Ok(Ok(description)) => Ok(Ok((description, causal_limit))),
        Ok(Err(e)) => Ok(Err(e)),
        Err(e) => Err(e),
    }
}

/// Allocates and fills a `FailureDescription` from `draft` (unfrozen; `CAUSES` `nil`).
fn build_description(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    pins: &Pins,
    draft: &Draft,
) -> Attempt<Oop> {
    let Some(class) = interp.well_known_class(w::FAILURE_DESCRIPTION) else {
        return Err(VmError::MissingClass("FailureDescription"));
    };
    // The fields array: `(name, value)` pairs, each a read-only 2-slot Array; `nil` for a
    // schemaless class (no payload, §33.3).
    let fields_h = if draft.schema.is_none() {
        None
    } else {
        let fields = match reporting_array(interp, heap, process, draft.fields.len())? {
            Ok(a) => a,
            Err(e) => return Ok(Err(e)),
        };
        let fields_h = pins.hold(interp, fields);
        for (k, &(name_h, value_h)) in draft.fields.iter().enumerate() {
            let pair = match reporting_array(interp, heap, process, 2)? {
                Ok(a) => a,
                Err(e) => return Ok(Err(e)),
            };
            rt_set_slot(heap, pair, 0, pins.get(interp, name_h))?;
            rt_set_slot(heap, pair, 1, pins.get(interp, value_h))?;
            heap.set_tag(pair, Tag::VALUE);
            rt_set_slot(heap, pins.get(interp, fields_h), k, pair)?;
        }
        heap.set_tag(pins.get(interp, fields_h), Tag::VALUE);
        Some(fields_h)
    };
    let delivery = sym(
        interp,
        heap,
        process,
        if draft.typed { "typed" } else { "descriptive" },
    )?;
    let delivery_h = pins.hold(interp, delivery);
    let tag = interp.alloc_tag(process);
    let description = match interp.alloc(
        heap,
        process,
        AllocRequest::pointers(class, fd::SLOT_COUNT)
            .with_tag(tag)
            .in_class(AllocationClass::Reporting),
    ) {
        Ok(oop) => oop,
        Err(VmError::Allocation(_)) => return Ok(Err(Exhausted)),
        Err(e) => return Err(e),
    };
    let nil = interp.nil();
    let get = |h: Option<usize>| h.map_or(nil, |h| pins.get(interp, h));
    rt_set_slot(heap, description, fd::TAG, pins.get(interp, draft.tag))?;
    rt_set_slot(heap, description, fd::SCHEMA, get(draft.schema))?;
    rt_set_slot(
        heap,
        description,
        fd::CLASS_NAME,
        pins.get(interp, draft.class_name),
    )?;
    rt_set_slot(
        heap,
        description,
        fd::DELIVERY,
        pins.get(interp, delivery_h),
    )?;
    rt_set_slot(heap, description, fd::MESSAGE_TEXT, get(draft.message_text))?;
    rt_set_slot(heap, description, fd::FIELDS, get(fields_h))?;
    rt_set_slot(heap, description, fd::CAUSES, nil)?;
    rt_set_slot(
        heap,
        description,
        fd::OMITTED,
        interp.boolean(draft.omitted),
    )?;
    rt_set_slot(
        heap,
        description,
        fd::TRUNCATED,
        interp.boolean(draft.truncated),
    )?;
    rt_set_slot(heap, description, fd::REASON, nil)?;
    rt_set_slot(heap, description, fd::ORIGIN, small(i64::from(process.pid)))?;
    Ok(Ok(description))
}

/// Reconstructs `description` for the observing `process` (ADR-011 F.3): a fresh typed
/// exception for a `#typed` description with a schema, the description itself otherwise.
pub fn reconstruct(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    description: Oop,
) -> Result<Reconstructed, VmError> {
    if !is_well_known(interp, heap, description, w::FAILURE_DESCRIPTION)
        || heap.len(description) < fd::SLOT_COUNT
    {
        return Ok(Reconstructed::Descriptive(description));
    }
    let delivery = rt_slot(heap, description, fd::DELIVERY)?;
    let schema = rt_slot(heap, description, fd::SCHEMA)?;
    if !symbol_is(heap, delivery, b"typed") || is_nil(interp, schema) {
        return Ok(Reconstructed::Descriptive(description));
    }
    let class = rt_slot(heap, schema, es::EXCEPTION_CLASS)?;
    if is_nil(interp, class) || heap.len(class) < class_object::SLOT_COUNT {
        return Ok(Reconstructed::Descriptive(description));
    }
    let class_index = interp.class_index_of_class(heap, class)?;
    let pins = Pins::open(interp);
    let description_h = pins.hold(interp, description);
    let class_h = pins.hold(interp, class);
    let tag = interp.alloc_tag(process);
    // Raw allocation in the observer's region: no `new`, no `initialize` (§19.11.8).
    let allocated = interp.alloc_instance(heap, process, class_index, 0, tag);
    let description = pins.get(interp, description_h);
    let class = pins.get(interp, class_h);
    pins.release(interp);
    let exception = match allocated {
        Ok(oop) => oop,
        Err(VmError::Allocation(_)) => return Ok(Reconstructed::Descriptive(description)),
        Err(e) => return Err(e),
    };
    // Nothing allocates below: the oops stay current.
    let named = heap.len(exception);
    let fields = rt_slot(heap, description, fd::FIELDS)?;
    let mut message_text_set = false;
    if !is_nil(interp, fields) {
        for i in 0..heap.len(fields) {
            let pair = rt_slot(heap, fields, i)?;
            let name = rt_slot(heap, pair, 0)?;
            let value = rt_slot(heap, pair, 1)?;
            if let Some(slot) = slot_index_of(interp, heap, class, name)?
                && slot < named
            {
                rt_set_slot(heap, exception, slot, value)?;
                if slot == exception_object::MESSAGE_TEXT {
                    message_text_set = true;
                }
            }
        }
    }
    // Omission defaults by position; `signalContext` and `cause` stay nil (§19.11.1).
    let schema = rt_slot(heap, description, fd::SCHEMA)?;
    let omissions = rt_slot(heap, schema, es::OMISSIONS)?;
    if !is_nil(interp, omissions) {
        for i in 0..heap.len(omissions) {
            let pair = rt_slot(heap, omissions, i)?;
            let name = rt_slot(heap, pair, 0)?;
            let default = rt_slot(heap, pair, 1)?;
            if symbol_is(heap, name, b"signalContext") || symbol_is(heap, name, b"cause") {
                continue;
            }
            if let Some(slot) = slot_index_of(interp, heap, class, name)?
                && slot < named
            {
                rt_set_slot(heap, exception, slot, default)?;
            }
        }
    }
    // The message text travels even when the schema does not declare it as a field.
    let text = rt_slot(heap, description, fd::MESSAGE_TEXT)?;
    if !message_text_set && !is_nil(interp, text) && named > exception_object::MESSAGE_TEXT {
        rt_set_slot(heap, exception, exception_object::MESSAGE_TEXT, text)?;
    }
    interp.mark_non_resumable(exception);
    Ok(Reconstructed::Typed(exception))
}

/// `FailureDescription class >> of: anException` (`failureEncode`): the description the trusted
/// encoder produces for repeated observation, or the SmallInteger-encoded minimal failure when
/// it could not be allocated. Fails unless the argument is an `Exception` the caller may read.
pub fn prim_encode(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let exception = call.arg(process, 0);
    if !exception.is_reference() || !is_kind_of(interp, heap, exception, w::EXCEPTION)? {
        return fail();
    }
    // The encoder reads by trusted access: the caller must hold read authority itself.
    if resolve(
        &interp.authority,
        &mut process.authority,
        heap.tag(exception),
        Access::Read,
    )
    .is_err()
    {
        return fail();
    }
    match encode(
        interp,
        heap,
        process,
        exception,
        Recipient::Repeated,
        &Limits::default(),
    )? {
        Encoded::Description(d) => ret(d),
        Encoded::Minimal(m) => ret(small(m.pack())),
    }
}

/// `FailureDescription >> reconstruct` (`failureReconstruct`): a fresh typed exception, or
/// `nil` when the description is descriptive or minimal.
pub fn prim_reconstruct(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let description = call.receiver(process);
    if !is_well_known(interp, heap, description, w::FAILURE_DESCRIPTION) {
        return fail();
    }
    match reconstruct(interp, heap, process, description)? {
        Reconstructed::Typed(e) => ret(e),
        Reconstructed::Descriptive(_) => ret(interp.nil()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minimal_failure_packs_into_a_small_integer() {
        let m = MinimalFailure::failed(Reason::EncodingExhaustion, 0xDEAD_BEEF);
        let word = m.pack();
        assert!(Oop::small_integer(word).is_some());
        assert_eq!(word >> 56, 0, "56 bits");
        let back = MinimalFailure::unpack(word).unwrap();
        assert_eq!(back.category, MinimalFailure::CATEGORY_FAILED);
        assert_eq!(back.reason(), Some(Reason::EncodingExhaustion));
        assert_eq!(back.flags, MinimalFailure::DETAIL_OMITTED);
        assert_eq!(back.origin, 0xDEAD_BEEF);
        assert_eq!(MinimalFailure::unpack(-1), None);
        assert_eq!(MinimalFailure::unpack(1 << 56), None);
        assert_eq!(Reason::from_u8(9), None);
        for reason in [
            Reason::ApplicationExhaustion,
            Reason::AdmissionExhaustion,
            Reason::EncodingExhaustion,
            Reason::ReconstructionExhaustion,
            Reason::ResultAssemblyExhaustion,
            Reason::CleanupFailureNoDetail,
            Reason::VmFault,
        ] {
            assert_eq!(Reason::from_u8(reason as u8), Some(reason));
            assert!(!reason.symbol().is_empty());
        }
        assert_eq!(Limits::default().causal_depth, 16);
    }
}
