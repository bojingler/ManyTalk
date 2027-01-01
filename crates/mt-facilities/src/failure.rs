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
//! | `#scalar` | an immediate, `nil`/`true`/`false`, a `Float`, `LargeInteger`, `Fraction` or `ScaledDecimal` | itself |
//! | `#immutableText` | a completed `String` or `Symbol` | itself, or a copy cut to `text_bytes` with `TRUNCATED` |
//! | `#immutableBytes` | a completed `ByteArray` | itself |
//! | `#completedValue` | a completed value whose embedded identity references pass the boundary engine for the recipient; a reference-free one (ADR-016 §2, FORMAT bit 14) at once, in O(1) | itself (F-34.3-179) |
//! | `#survivingReference` | any reference passing the boundary engine for the recipient | itself; the description that a `TransactionFailure` or an `IndependentFailure` carries, where it may not pass, described again (the module `children`) |
//! | `#optional` | `nil` or any of the above | as such |
//! | `#boundedSequence` | an array literal or a read-only Array ([`declarations::is_sequence`]) whose elements are each admissible under one of the above | a fresh read-only Array, cut to `sequence_len` with `TRUNCATED` |
//! | `#projection`, `#described` | anything (ADR-016 §3; `#described` encodes as `#projection` while the describers of §4 do not exist) | itself when admissible as a value, else a fresh `ProjectedDescription` through the object's class's export projection, with explicit marks (the projection module of this crate) — never a violation |
//!
//! `nil` — an unset field — is a completed value and admissible under every kind.
//!
//! A sequence is the only object taken apart. Any other whose slots are references, an Interval, an
//! Association, a read-only object of the runtime, is no sequence but one thing with fields, and
//! violates the kind: no program has said that they may leave.
//!
//! An omitted field (the schema's `#omitting`) is not read, and `OMITTED` records that the
//! description is incomplete (F-34.3-178).
//!
//! **The size of a payload** (§1.4, §19.8). [`Limits::payload_nodes`] and
//! [`Limits::payload_bytes`] bound what one description carries by its representation size, as
//! [`mt_values::Representations`] counts it: each distinct representation once in the whole payload,
//! however many paths reach it and however it was built, and a number by its bits, eight to a byte.
//! Two payloads of values that are `==` therefore meet the limits alike, and the nesting of a value
//! is no size. A field that does not fit is omitted as a whole, with `TRUNCATED` and `OMITTED` set
//! and descriptive delivery; a number is never exported with fewer digits. A `#projection` field
//! says the same in its `ProjectedDescription`; those fields come last, with what the others leave,
//! so that a large projection takes no other field's place.
//!
//! A field violating its kind makes the export fall back
//! to **descriptive delivery** of the same tag with the offending field omitted and `OMITTED`
//! set — never a silently unfaithful typed description (§19.8, §19.11.6). A class without a
//! schema is delivered descriptively with `TAG := class name` and no payload (§33.3). The
//! `cause` chain (`exception_object::CAUSE`) is encoded into `CAUSES` — one description per
//! cause, each through its own schema or descriptively — up to the schema's `causalLimit`
//! (default [`Limits::causal_depth`]); a longer chain, a cycle (cut by identity) or a cause that the
//! execution may not read (§19.11.5: `Encoder::readable`, asked for each, and for the exception
//! itself: `encode_one`) sets
//! `TRUNCATED` (F-34.3-183). In the outcome of a process (§8.9, slice NF1) `CAUSES` goes on beside
//! that limit with what the failure contains besides: the child failures of a structured failure
//! ([`Limits::children`]; at an abort boundary too, the module `children`), and last, for a process whose cancellation was under way, a descriptive
//! one with `#CancellationDescription` as its tag and class name ([`Limits::cancelled`]). A cause that is a
//! structured failure has its child failures in the `CAUSES` of its own description
//! ([`Limits::aggregate_entries`]).
//!
//! What the failing process or transaction offered (§19.12.11; ADR-041 H) comes with the exception
//! ([`Failed`]) and becomes the description's `LAPSED_OFFER`. The module `offers` makes it, with a
//! second description of the exception, the summary, encoded here under [`Mode::Summary`]
//! (`Summary`).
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
//! (`Interpreter::mark_non_resumable`) with the kind [`NonResumable::Reconstructed`], so that
//! `exceptionResume` on it signals `ProtectedSemanticsError`. A `#descriptive` or `#minimal`
//! description is answered as data for the caller to wrap in `IndependentFailure` (F-34.3-182).
//! [`reconstruct_in`] is the same with the placement and the kind a [`Rebuild`] names, and tells
//! a description that is not typed, one whose schema names no class a reconstruction could
//! establish (§19.8's unsupported information) and an allocation failure apart: the abort
//! boundary's reconstruction ([`NonResumable::Boundary`], ADR-019 L.4–L.5) delivers a
//! `TransactionFailure` for the first two and the reserved one for the last (L.6–L.7).
//!
//! # At a transaction's abort boundary (ADR-019 L.3–L.4; WS-X1.1)
//!
//! `mt_tx`'s hooks run the same encoder with [`Recipient::AbortBoundary`] before the rollback and
//! [`reconstruct_in`] after it. Three things differ from a settlement's export:
//!
//! - **The verdicts** are the boundary engine's for the recipient: an identity object the aborted
//!   attempt allocated fails whatever its class (§19.5; F-34.3-156), also embedded in a value
//!   (F-34.3-056, F-34.3-180), while the receiving domain's own storage from before the attempt
//!   survives as a `#survivingReference` (§19.4; F-34.3-181).
//! - **Values are copied out.** A completed value the attempt allocated has no identity (§1.1):
//!   wherever the description would hold it — a payload, a text, a sequence element, a value in a
//!   projected position — `Encoder::carry` answers a fresh copy outside the attempt's chunks, its
//!   components copied the same way, each once, completed through the value semantics (no
//!   constructor runs, F-34.3-057; a Symbol is the interned one). The limits are those of every
//!   export and do not ask where a value was allocated. F-34.3-055 keeps every field.
//! - **The placement** ([`Placement::OutsideAttempt`]): every allocation — the description, its
//!   arrays, cut texts, projections, the copies — goes outside the attempt's chunks
//!   (`AllocRequest::outside_attempt`) with `Interpreter::runtime_tag`'s tag and is charged to no
//!   lease (`AllocRequest::for_runtime`), so the rollback leaves it whole. The fault hook
//!   `(DuringFailureEncoding, Reporting, FailureEncode)` precedes every Reporting allocation.
//!
//! # Reading in the attempt's view (ADR-019 L.3; WS-X1.1, WS-X1.2)
//!
//! Every read the export makes is the failing execution's (§19.2: "Descriptive values may report
//! valid tentative computations"; §19.11.5). The exception's fields and owned payloads are the
//! attempt's tentative values, read plainly (C.1). A shared location — a field of a region-0
//! exception or of a cause, a slot or 64-bit unit of a region-0 or shared region's object a
//! projection describes — is read through the process's access mode (`Encoder::field`,
//! `Encoder::bytes_of`): inside an attempt its view (D.3) — its own redo first, otherwise a
//! read-set entry, an extension past `rv` revalidating the rest —, so the reads of WS-T1.2,
//! WS-T2.2 and WS-A9.4 reach the export unchanged and a projection's reads join the read set that
//! later reads and a commit validate (ADR-016 §3: "Projection reads are payload extraction"). The
//! mode is the attempt's at every export point inside one — the abort boundary, which exports
//! before the rollback with the record in place, and a `FailureDescription of:` the attempt runs —
//! and `Plain` everywhere else: a settlement exports after its attempt was rolled back (B.7), and
//! ordinary execution has no record. A read that cannot be made consistent — a failed extension —
//! answers [`Encoded::Retry`] (a commit's hold is waited for, D.6), and the export reads
//! nothing more: the attempt retries instead of exporting (§19.2: "internal conflict retries do not
//! export application failure descriptions"), through WS-T1.2's transition, and the next attempt's
//! export delivers. The code-epoch comparison comes first (B.10; `mt_tx::export`).
//!
//! A reference read out of a shared location — possibly out of the attempt's own redo buffer —
//! is validated like every other (§19.4–19.5): one into the attempt's chunks fails, so a field of
//! the exception declared `#survivingReference` that holds one makes the delivery descriptive with
//! the field omitted (F-34.3-180's shape) and a projection describes it instead; one from before
//! the attempt — the receiving domain's own storage, a shared or protocol object — crosses as a
//! surviving reference that keeps its identity, its contents those the rollback restores ("not a
//! snapshot of prior contents"), and the shared slot it was read from shows the value it had
//! before the attempt, since the attempt's redo entry is dropped with it.
//!
//! # The trusted accessors (ADR-019 C.11; WS-T1.4)
//!
//! - **Reads.** A field of the exception or of a cause goes through `Encoder::field`: a shared
//!   location through the process's mode in every export — the attempt's view inside an attempt,
//!   `Plain`'s versioned read outside one (§3.4) —, owner-only storage plainly, as the mode
//!   itself reads it (C.1). Schemas, class objects, frozen descriptions, completed texts and
//!   values and read-only sequences are untracked (C.9). Projections: the projection module.
//! - **Stores** only fill objects this code just allocated: `Placement::fill` for an export's
//!   — a store into an object of the current allocation frame for a producer's or a
//!   `FailureDescription of:`'s, bookkeeping outside the aborted attempt's chunks at an abort
//!   boundary (C.6) —, trusted stores into the fresh instance of a reconstruction, which runs in
//!   the current frame (after the rollback at an abort boundary). The encoder writes no field of
//!   the exception it encodes.
//!
//! # Rooting
//!
//! The encoder allocates while it holds oops; every oop it keeps across an allocation lives in
//! the interpreter's pinned set through `Pins` handles (`support.rs`) and is re-read after each
//! allocation.

use mt_authority::boundary::{self, Mode, Recipient};
use mt_authority::shared::CellError;
use mt_authority::tm::{Conflict, VerdictEntry, VerdictOp, VerdictOutcome, VerdictSubject};
use mt_authority::{Access, AccessFault, ModeFault};
use mt_core::layout::{
    class_object, exception_escape_schema as es, exception_object, failure_description as fd,
    well_known_classes as w,
};
use mt_core::{AllocationClass, AttemptId, Branch, FaultOperation, InjectionPoint, Oop, Tag};
use mt_heap::{AllocRequest, Heap};
use mt_interp::transactions::{InAttempt, Mode as _};
use mt_interp::{Interpreter, NonResumable, PrimCall, PrimResult, VmError, declarations};
use mt_process::{Failed, Process, RetryWait};

use crate::carry::{Excess, attempt};
use crate::children::{
    ChildFailures, carried_description, description_among_causes, failure_of_body, offer_of_body,
};
use crate::offers;
use crate::projection::Descriptions;
use crate::support::{
    Out, Pins, array_class, fail, is_kind_of, is_nil, is_well_known, ret, rt_int,
    rt_set_bookkeeping_slot, rt_set_slot, rt_shared_bytes, rt_shared_slot, rt_slot, slot_index_of,
    small, sym, symbol_is,
};

/// The bounds of one export (ADR-011 F.2; ADR-016 §3 for the projection caps).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Causes encoded into `CAUSES` when the schema declares no `causalLimit`.
    pub causal_depth: u8,
    /// Bytes of `#immutableText` kept before the text is cut and `TRUNCATED` set.
    pub text_bytes: usize,
    /// Elements of a `#boundedSequence` kept before the sequence is cut; also the cap on the
    /// `#sequenceLength` of every projection.
    pub sequence_len: usize,
    /// The nodes one description may carry (§1.4, §19.8): its fields, the elements of its
    /// sequences and its projected descriptions, and the fields of each distinct value among what
    /// they hold, once.
    pub payload_nodes: usize,
    /// The bytes one description may carry: the elements of each distinct text, byte sequence, word
    /// value, character and number among what it holds, once. The unit of a number is the byte: its
    /// bits as §1.4 counts them, divided by eight and rounded up.
    pub payload_bytes: usize,
    /// The cap on the `#depth` of a projected description: levels of nested descriptions below
    /// one `#projection` field (ADR-016 §3: a projection's declared limits are capped by the
    /// export's, §19.8).
    pub projection_depth: usize,
    /// The pid every description names as its `ORIGIN`; `None` for the encoding process's (slice
    /// WS-K96: a description its creator's observation makes for a process that ran out of
    /// memory names that process, `mt_interp::Interpreter::exhaustion_description`).
    pub origin: Option<u64>,
    /// Whether the exception is the outcome of a process whose cancellation was under way (§8.9;
    /// slice NF1): the description's `CAUSES` then end with one of the cancellation.
    pub cancelled: bool,
    /// Whether the child failures a structured failure retains, descriptions already, follow its
    /// own causes in `CAUSES` (the module `children`): in an outcome (§8.9) and at a transaction's
    /// abort boundary (§19.11.9), where the exception is gone.
    pub children: bool,
    /// The child failures one export describes again, on all levels (§27.6.6).
    pub child_failures: usize,
    /// The child failures that the exception and the structured failures among its causes bring into
    /// one description together, as many as one of them retains (§27.6.6). The exception's own come
    /// first, all of them; the causes, in their order, share what they leave.
    pub aggregate_entries: usize,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            causal_depth: 16,
            text_bytes: 4096,
            sequence_len: declarations::SEQUENCE_LIMIT,
            payload_nodes: 1 << 16,
            payload_bytes: 1 << 24,
            projection_depth: 32,
            origin: None,
            cancelled: false,
            children: false,
            child_failures: 1024,
            aggregate_entries: mt_ledger::AGGREGATE_ENTRIES,
        }
    }
}

/// The §27.6.4 reasons and the no-allocation failure record (ADR-011 C.3) are the ledger's:
/// one definition serves settlement, publication and the encoder's fallback. `pack`/`unpack`
/// carry a record's category, reason and flags in a SmallInteger (24 bits); its origin, a 48-bit
/// pid, travels in the handle's `ORIGIN` slot (ADR-018 A.1), so `FailureDescription of:`
/// answering the packed form leaves the origin implicit: the caller.
pub use mt_ledger::{MinimalFailure, Reason};

/// The encoder's fallback record (§27.6.4): `reason` at `origin` (a pid), detail omitted.
pub fn minimal_failure(reason: Reason, origin: u64) -> MinimalFailure {
    MinimalFailure::new(reason, origin).with_flag(mt_ledger::flags::DETAIL_OMITTED)
}

/// What [`encode`] produced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoded {
    /// A `FailureDescription` (tag `VALUE`).
    Description(Oop),
    /// The description could not be allocated: the no-allocation record.
    Minimal(MinimalFailure),
    /// Inside an attempt only — at its abort boundary, or in a `FailureDescription of:` it runs: a
    /// read of a shared location through the attempt's mode — a field of the exception or of a
    /// cause, a slot or unit a projection reads — could not be made consistent (its extension
    /// failed), so the attempt retries instead of
    /// exporting (ADR-019 L.3, B.6, D.3, D.6; §19.2). Nothing was delivered, the minimal record
    /// neither. It carries the conflict, which decides how the attempt recovers: a family member's
    /// `Conflict::Doomed`, a stale read its parent's view holds, retries the whole transaction
    /// (ADR-020 E.1–E.3), since the member running again would only meet it again.
    Retry(Conflict),
    /// Inside an attempt only: a read through the attempt's mode could not join its read set —
    /// past the bound of a family member's, or a failed growth: a witness exhaustion (ADR-020 F.6;
    /// slice WS-X2.1) —, so nothing is exported and the attempt takes F.6's path, as for any read
    /// of its own that meets the bound (`Conflict::Exhausted`): an outer attempt aborts without a
    /// retry, which would meet the same bound, and a member hands in an exhaustion.
    Exhausted,
}

/// Where the encoder's and the reconstruction's allocations go (ADR-019 L.3–L.4, C.6; ADR-020
/// F.2, F.5, G.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    /// The producer's working domain, whatever it has selected (`Interpreter::runtime_tag`,
    /// charged to no lease's quota; §4.14.5): a settlement's export, `FailureDescription of:`
    /// (ADR-011 F.2) and a typed failure's reconstruction. Inside an attempt, its chunks.
    Producer,
    /// Outside the aborted attempt's chunks (`AllocRequest::outside_attempt`), with the tag
    /// `Interpreter::runtime_tag` answers — the receiving domain's — and charged to no lease's
    /// quota (`AllocRequest::for_runtime`): an outer abort boundary's export and reconstruction,
    /// which the rollback must leave whole (ADR-019 L.3–L.4, C.6).
    OutsideAttempt,
    /// The worker's current allocation frame — the label the boundary made current —, with the
    /// runtime tag and charged to no lease's quota: a closed child's boundary (ADR-020 F.2, F.5,
    /// G.4; slice WS-X2.1). At a layer's boundary the layer's own label is detached for the
    /// export and discarded before the reconstruction, so both land in the enclosing label's
    /// chunks, the domain its failure belongs to after the child's abort (§19.9: "they belong to
    /// the parent transaction"); at a member's boundary the export lands under the member's
    /// report label, which travels with its contribution.
    CurrentLabel,
}

impl Placement {
    /// The placement of an export for `recipient`.
    pub fn of(recipient: Recipient) -> Placement {
        match recipient {
            Recipient::AbortBoundary { .. } => Placement::OutsideAttempt,
            _ => Placement::Producer,
        }
    }

    /// `request` placed: its tag, and for an abort boundary for the runtime — outside the attempt
    /// at the outer one.
    pub fn request(
        self,
        interp: &Interpreter,
        process: &mut Process,
        request: AllocRequest,
    ) -> Result<AllocRequest, VmError> {
        Ok(match self {
            // An exception's description and the exception rebuilt from it are the runtime's, for
            // the execution alone (§4.14.5, §19.11.8): the working domain, no lease's quota.
            Placement::Producer => request.with_tag(interp.runtime_tag(process)?).for_runtime(),
            Placement::OutsideAttempt => request
                .with_tag(interp.runtime_tag(process)?)
                .for_runtime()
                .outside_attempt(),
            Placement::CurrentLabel => request.with_tag(interp.runtime_tag(process)?).for_runtime(),
        })
    }

    /// Whether this placement puts an allocation outside the attempt's chunks
    /// (`AllocRequest::outside_attempt`).
    pub(crate) fn outside_attempt(self) -> bool {
        self == Placement::OutsideAttempt
    }

    /// Stores `value` into slot `index` of `oop`, an object this export or reconstruction just
    /// allocated under this placement, before anything else can reach it (ADR-019 C.11, C.6):
    /// with [`Placement::Producer`] and [`Placement::CurrentLabel`] the object lies in the current
    /// allocation frame — inside an attempt (`FailureDescription of:` there) its chunks, at a
    /// closed child's boundary the label the boundary made current —, a store into an object of
    /// the label the worker allocates for (`rt_set_slot`, whose debug check confirms it); with
    /// [`Placement::OutsideAttempt`] it lies outside the aborted attempt's chunks by design, so
    /// that the rollback leaves the export whole (L.3), which makes the store bookkeeping
    /// (`rt_set_bookkeeping_slot`): an object the runtime allocated outside the attempt to
    /// outlive it.
    pub(crate) fn fill(
        self,
        heap: &mut Heap,
        oop: Oop,
        index: usize,
        value: Oop,
    ) -> Result<(), VmError> {
        match self {
            Placement::Producer | Placement::CurrentLabel => rt_set_slot(heap, oop, index, value),
            // C.11 bookkeeping: the export's own allocation outside the attempt's chunks (C.6).
            Placement::OutsideAttempt => rt_set_bookkeeping_slot(heap, oop, index, value),
        }
    }
}

/// What [`reconstruct`] produced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reconstructed {
    /// A fresh, non-resumable exception of the schema's class.
    Typed(Oop),
    /// The description itself: delivery is descriptive or minimal.
    Descriptive(Oop),
}

/// How [`reconstruct_in`] allocates and records a typed reconstruction (ADR-011 F.3; ADR-019
/// L.4–L.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rebuild {
    /// Where the fresh exception is allocated: the observer's current allocation domain for a
    /// future's failure, outside the attempt with the runtime tag at an abort boundary.
    pub placement: Placement,
    /// Its allocation class (ADR-011 G): `Application` for a future's, as before M5;
    /// `Reporting` at an abort boundary.
    pub alloc_class: AllocationClass,
    /// The kind of its non-resumable record (L.5).
    pub kind: NonResumable,
}

/// What [`reconstruct_in`] produced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rebuilt {
    /// A fresh, non-resumable exception of the schema's class, recorded with the kind asked for.
    Typed(Oop),
    /// The description is not `#typed` (descriptive or minimal delivery, or no schema).
    Descriptive,
    /// The description is `#typed`, but its schema names no class a reconstruction could
    /// establish without application code: the information is unsupported (§19.8).
    Unsupported,
    /// An allocation failed — the instance, or the growth of the non-resumable record — (§27.6.10
    /// row 3): nothing was delivered.
    Exhausted,
}

/// The representation kinds of §19.11.4, and ADR-016 §3's `#projection` (`#described`, the
/// describer kind of ADR-016 §4, parses as `#projection` while describers do not exist).
/// `mt_core::layout::exception_escape_schema::REPRESENTATION_KINDS` is the vocabulary the image
/// builder validates against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Scalar,
    ImmutableText,
    ImmutableBytes,
    CompletedValue,
    SurvivingReference,
    Optional,
    BoundedSequence,
    Projection,
}

impl Kind {
    pub(crate) fn parse(heap: &Heap, symbol: Oop) -> Option<Kind> {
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
            b"projection" | b"described" => Kind::Projection,
            _ => return None,
        })
    }
}

/// Allocation failure of a Reporting-class object.
pub(crate) struct Exhausted;

/// `Ok(Ok(v))` success, `Ok(Err(Exhausted))` a Reporting allocation failed, `Err` a broken
/// layout.
pub(crate) type Attempt<T> = Result<Result<T, Exhausted>, VmError>;

/// Turns an allocation failure — the heap's refusal, or a refused tag or quota — into
/// `Exhausted` (§27.6.4: the export then falls back to the minimal record).
pub(crate) fn reporting<T>(result: Result<T, VmError>) -> Attempt<T> {
    match result {
        Ok(v) => Ok(Ok(v)),
        Err(VmError::Allocation(_) | VmError::AllocFault(_)) => Ok(Err(Exhausted)),
        Err(e) => Err(e),
    }
}

/// The fault hook before a Reporting allocation of the encoder (ADR-011 G).
pub(crate) fn reporting_check() -> Result<(), Exhausted> {
    mt_ledger::check(
        InjectionPoint::DuringFailureEncoding,
        AllocationClass::Reporting,
        FaultOperation::FailureEncode,
    )
    .map_err(|_| Exhausted)
}

/// What a refused read of a shared location means for an export ([`refused`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refused {
    /// The attempt retries instead of exporting ([`Encoded::Retry`]; ADR-019 L.3, B.6), for the
    /// conflict, which decides a family member's recovery (ADR-020 E.1–E.3).
    Retry(Conflict),
    /// The read could not join the attempt's read set, a witness exhaustion: the attempt takes
    /// F.6's path instead of exporting ([`Encoded::Exhausted`]; ADR-020 F.6).
    Exhausted,
    /// The field cannot be read: a kind violation of the exception's field, which makes the
    /// delivery descriptive (§19.11.6), or a projection's `#unreadable` (ADR-016 §3).
    Unreadable,
    /// A slot outside its object or an orec that is no state word: a broken layout, as before.
    Layout,
}

/// What the mode's refusal `fault` of a shared read means for the export (ADR-019 L.3, D.3; §19.2).
/// A commit's hold is none: the read waits for it (D.6).
///
/// - a failed extension (`ModeFault::Conflict`: the read set could not be revalidated, or the
///   location changed between the sample and the recheck) retries the attempt for that conflict —
///   `Conflict::Doomed`, a member's stale retained read, reaches its transaction — "internal
///   conflict retries do not export application failure descriptions" (§19.2). Only an
///   attempt's mode answers it;
/// - a read the read set could not take (`Conflict::Exhausted`: a family member's bound, or a
///   failed growth; ADR-020 F.6) is a witness exhaustion, which no retry recovers: the attempt
///   takes F.6's path (slice WS-X2.1);
/// - a refusal before effect (`ModeFault::Access`) and the grant states of a cell, which no slot
///   has, leave the field unreadable, explicitly (a descriptive delivery, a projection's
///   `#unreadable`), never a silent omission (§19.11.6);
/// - a slot outside its object (`Bounds`) and an orec that is no state word (`Corrupt`) are a
///   broken layout, as they were before;
/// - a write that a transaction's pause holds back (`ModeFault::HeldBack`, §16.8.2) is no read, and a
///   broken layout here;
/// - a speculative attempt's guard (`ModeFault::Guard`, ADR-022 C.4; slice M8.0) never reaches an
///   export — a shell runs outside every transaction, and its every signal is a guard before any
///   handler search (B.2) — and is a defect here, reported as a broken layout.
pub(crate) fn refused(fault: ModeFault) -> Refused {
    match fault {
        ModeFault::Conflict(Conflict::Exhausted) => Refused::Exhausted,
        ModeFault::Conflict(conflict) => Refused::Retry(conflict),
        ModeFault::Cell(CellError::Bounds | CellError::Corrupt)
        | ModeFault::Guard
        | ModeFault::HeldBack(_) => Refused::Layout,
        ModeFault::Cell(_) | ModeFault::Access(_) => Refused::Unreadable,
    }
}

/// The bounds and the recipient of one export.
pub(crate) struct Encoder<'a> {
    pub(crate) recipient: Recipient,
    /// How a reference is judged for the recipient: `RepeatedSharing`, or `Summary` while the
    /// summary of an offer is made (§19.12.3).
    pub(crate) mode: Mode,
    pub(crate) limits: &'a Limits,
    /// The descriptions of values made so far (the projection module: a value is described once in
    /// one context at one depth).
    pub(crate) descriptions: Descriptions,
    /// Whether the exception may not be read, so that its description says that a failure was there and of
    /// which class, and nothing else (§19.11.5; [`encode_one`]).
    pub(crate) withheld: bool,
    /// Whether what is encoded is what a description holds that is made again, where a description below
    /// was made by the encoder and is no value of the program's (the projection module).
    pub(crate) remaking: bool,
    /// The first conflict a read or an authority of this export met ([`conflicted`]
    /// (Self::conflicted)): the export is a retry for it ([`Encoded::Retry`]; ADR-019 L.3), or,
    /// for `Conflict::Exhausted`, a witness exhaustion ([`Encoded::Exhausted`]; ADR-020 F.6).
    /// Either way it reads nothing more.
    pub(crate) conflict: Option<Conflict>,
    /// How many descriptions in fields of descriptions this one lies in (the module `children`).
    pub(crate) nested: usize,
    /// Where this export's allocations go ([`Placement::of`] the recipient, unless the boundary
    /// asked for another: [`encode_placed`]).
    placement: Placement,
    /// The boundary verdicts of this export's admissibility checks (ADR-020 D.3, F.2; slice
    /// WS-X2.1), for the encoder to record in the witness log of the record it runs in — a family
    /// member's keeps them (`mt_interp::local_grants::record_verdict_of`), every other record and
    /// execution none. Interior, since the checks borrow the encoder shared.
    verdicts: std::cell::RefCell<Vec<VerdictEntry>>,
}

impl Encoder<'_> {
    /// A fresh encoder of one exception of the chain for `recipient`, its allocations placed by
    /// `placement`, with an empty payload under `limits`.
    fn new<'l>(
        interp: &mut Interpreter,
        recipient: Recipient,
        limits: &'l Limits,
        placement: Placement,
    ) -> Encoder<'l> {
        let known = interp.known_classes().copied();
        let exported = interp.exported_mut();
        exported.carried.begin(known);
        exported
            .carried
            .open(limits.payload_nodes, limits.payload_bytes);
        exported.described.begin(known);
        exported.made.clear();
        Encoder {
            recipient,
            mode: Mode::RepeatedSharing,
            limits,
            descriptions: Descriptions::default(),
            withheld: false,
            remaking: false,
            conflict: None,
            nested: 0,
            placement,
            verdicts: std::cell::RefCell::new(Vec::new()),
        }
    }

    /// The aborted attempt whose boundary this export crosses, if any.
    pub(crate) fn aborted(&self) -> Option<AttemptId> {
        match self.recipient {
            Recipient::AbortBoundary { attempt, .. } => Some(attempt),
            _ => None,
        }
    }

    /// Where this export's allocations go.
    pub(crate) fn placement(&self) -> Placement {
        self.placement
    }

    /// Records the boundary verdicts this encoder's checks took in the witness log of the record
    /// `process` runs in (ADR-020 D.3; `record_verdict_of` keeps them for a family member only,
    /// whose establishment checks the verdicts a preceding position decided).
    fn record_verdicts(&self, process: &mut Process) {
        for entry in self.verdicts.take() {
            mt_interp::local_grants::record_verdict_of(process, entry);
        }
    }

    /// A fresh Array of `len` nils for this export (Reporting, [`Encoder::placement`]).
    pub(crate) fn array(
        &self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        len: usize,
    ) -> Attempt<Oop> {
        reporting_array(interp, heap, process, len, self.placement())
    }

    /// A fresh completed byte value of the well-known class `position` holding `bytes`, for this
    /// export: Reporting, after the fault hook, placed outside the attempt at an abort boundary.
    pub(crate) fn fresh_byte_value(
        &self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        position: usize,
        bytes: &[u8],
    ) -> Attempt<Oop> {
        if let Err(e) = reporting_check() {
            return Ok(Err(e));
        }
        reporting(interp.new_byte_value_for(
            heap,
            process,
            position,
            bytes,
            AllocationClass::Reporting,
            self.placement().outside_attempt(),
        ))
    }

    /// Slot `slot` of `object`, the exception being encoded, one of its causes, or an object a
    /// projection describes (ADR-019 L.3, C.11; §19.11.5: extraction reads stored fields
    /// directly), read in the view of the execution that fails (§19.2: "Descriptive values may
    /// report valid tentative computations"):
    ///
    /// - **a shared location** — a slot of a region-0 object or of a shared region's object
    ///   (`mt_authority::shares`; D.7, J.3) — through the process's access mode, built over
    ///   `Process.attempt` on this cold path (`rt_shared_slot`). Inside an attempt — at its abort
    ///   boundary, before the rollback, or in a `FailureDescription of:` the attempt runs — that is
    ///   the attempt's view (D.3): its own redo entry answers first, otherwise the read joins the
    ///   read set at a version within `rv`, or extends past it, so that it is validated with the
    ///   attempt's other reads (L.3: "a projection's reads join the read set"); an object the
    ///   attempt allocated itself is read plainly there (J.7). Outside one — a settlement's export,
    ///   a `FailureDescription of:` in ordinary execution — `Plain`'s versioned read, which never
    ///   observes a commit in part (§3.4; D.2), both under the slot's stripe (D.1);
    /// - **any other slot** — owner-only storage, whose tentative values inside an attempt are what
    ///   a description may report (§19.2, C.1) — with [`rt_slot`]'s plain load.
    ///
    /// A read that cannot be made consistent — its extension failed — marks the export
    /// a retry ([`Encoded::Retry`];
    /// §19.2: "internal conflict retries do not export application failure descriptions"), and
    /// from then on the export reads nothing: a further read would act on a view the attempt
    /// cannot keep (B.9's opacity), and nothing it built is delivered ([`refused`]).
    ///
    /// The caller has asked whether it may read `object` ([`readable`](Self::readable)), and may have
    /// allocated since. A loan over a shared region can begin at any allocation, so an object in one is
    /// asked for again here (ADR-018's amendment "what a verdict rests on once the lock is released",
    /// point 2).
    ///
    /// `Ok(None)`: the field could not be read, which the caller treats as a kind violation —
    /// never as a silent omission (§19.11.6) —, or a projection as an unreadable object.
    pub(crate) fn field(
        &mut self,
        interp: &Interpreter,
        heap: &Heap,
        process: &mut Process,
        object: Oop,
        slot: usize,
    ) -> Result<Option<Oop>, VmError> {
        if self.conflict.is_some() || !self.still_readable(interp, heap, process, object) {
            return Ok(None);
        }
        let read = rt_shared_slot(
            &mut InAttempt::access(&mut process.attempt),
            &interp.authority,
            heap,
            object,
            slot,
        );
        self.read_or_refused(read, "slot read")
    }

    /// The bytes of the byte object `object` a projection describes (ADR-019 L.3, J.3, C.11): a
    /// copy of its bytes, read unit by unit through the process's access mode when it is a
    /// region-0 or shared region's object (`rt_shared_bytes`) — each 64-bit unit one shared
    /// access in the attempt's view or `Plain`'s, as [`field`](Self::field) reads a slot, a refusal
    /// meaning what it means there —, plainly otherwise. `Ok(None)` when they cannot be read.
    pub(crate) fn bytes_of(
        &mut self,
        interp: &Interpreter,
        heap: &Heap,
        process: &mut Process,
        object: Oop,
    ) -> Result<Option<Vec<u8>>, VmError> {
        if self.conflict.is_some() || !self.still_readable(interp, heap, process, object) {
            return Ok(None);
        }
        let read = rt_shared_bytes(
            &mut InAttempt::access(&mut process.attempt),
            &interp.authority,
            heap,
            object,
        )
        .map(std::borrow::Cow::into_owned);
        self.read_or_refused(read, "byte read")
    }

    /// `read` as [`field`](Self::field) and [`bytes_of`](Self::bytes_of) answer it: the value, or
    /// what the mode's refusal means for this export ([`refused`]) — a retry, which marks the
    /// export, an unreadable field, or the broken layout `what` names.
    fn read_or_refused<T>(
        &mut self,
        read: Result<T, ModeFault>,
        what: &'static str,
    ) -> Result<Option<T>, VmError> {
        match read {
            Ok(value) => Ok(Some(value)),
            Err(fault) => match refused(fault) {
                Refused::Retry(conflict) => {
                    self.conflicted(conflict);
                    Ok(None)
                }
                Refused::Exhausted => {
                    self.conflicted(Conflict::Exhausted);
                    Ok(None)
                }
                Refused::Unreadable => Ok(None),
                Refused::Layout => Err(VmError::Layout(what)),
            },
        }
    }

    /// Ends the export for `conflict`, the first it meets: a read it could not make consistent or
    /// record, or authority that came back while the attempt ran and that no view keeping its reads
    /// can take (§3.4.1; ADR-019 C.2). The conflict travels with the export's answer to the retry
    /// (ADR-020 E.1–E.3).
    pub(crate) fn conflicted(&mut self, conflict: Conflict) {
        self.conflict.get_or_insert(conflict);
    }

    /// Whether `value` may reach the recipient (§19.4–19.5): a reference-free value at once, any
    /// other by the boundary engine, whose verdict an export at an abort boundary keeps as a
    /// witness entry for the record it runs in (ADR-020 D.3, F.2; slice WS-X2.1), the
    /// subject the value's tag. A value the description holds already was found admissible, but not
    /// for a summary, which admits less.
    pub(crate) fn admissible(&self, interp: &Interpreter, heap: &Heap, value: Oop) -> bool {
        if self.passes_unseen(heap, value)
            || (self.mode != Mode::Summary && interp.exported().carried.holds(value))
        {
            return true;
        }
        let decided = boundary::validate(heap, &interp.authority, value, self.recipient, self.mode);
        if matches!(self.recipient, Recipient::AbortBoundary { .. })
            && value.is_reference()
            && !heap.is_reference_free(value)
        {
            self.verdicts.borrow_mut().push(VerdictEntry {
                subject: VerdictSubject::Tag(heap.tag(value)),
                op: VerdictOp::Boundary(self.recipient),
                verdict: match decided.verdict {
                    Ok(()) => VerdictOutcome::Admitted,
                    Err(violation) => VerdictOutcome::Boundary(violation),
                },
                decider: decided.decider,
            });
        }
        decided.verdict.is_ok()
    }

    /// Whether `value` is admissible in O(1): a reference-free value (ADR-016 §2) is so for every
    /// recipient. A summary has no request, which may hold no reference, so the engine looks
    /// (§19.12.3).
    pub(crate) fn passes_unseen(&self, heap: &Heap, value: Oop) -> bool {
        self.mode != Mode::Summary && heap.is_reference_free(value)
    }

    pub(crate) fn is_scalar(&self, interp: &Interpreter, heap: &Heap, value: Oop) -> bool {
        declarations::is_scalar(interp, heap, value)
    }

    pub(crate) fn is_text(&self, interp: &Interpreter, heap: &Heap, value: Oop) -> bool {
        declarations::is_text(interp, heap, value)
    }

    pub(crate) fn is_bytes(&self, interp: &Interpreter, heap: &Heap, value: Oop) -> bool {
        declarations::is_bytes(interp, heap, value)
    }

    /// `#completedValue` (§19.3, F-34.3-179): a completed value whose embedded identity
    /// references pass the boundary engine for the recipient. A reference-free value (ADR-016
    /// §2, FORMAT bit 14) has none and is admitted in O(1), whatever its size and depth, but for a
    /// summary.
    pub(crate) fn is_completed_value(&self, interp: &Interpreter, heap: &Heap, value: Oop) -> bool {
        if !value.is_reference() || self.passes_unseen(heap, value) {
            return true;
        }
        heap.branch(value) == Branch::Value
            && heap.is_completed(value)
            && self.admissible(interp, heap, value)
    }

    /// Whether `value` is admissible under one of the element kinds (the `#optional` and
    /// `#boundedSequence` element rule).
    pub(crate) fn is_any(&self, interp: &Interpreter, heap: &Heap, value: Oop) -> bool {
        self.is_scalar(interp, heap, value)
            || self.is_text(interp, heap, value)
            || self.is_bytes(interp, heap, value)
            || self.is_completed_value(interp, heap, value)
            || (value.is_reference() && self.admissible(interp, heap, value))
    }

    /// Encodes one field value under `kind`: `Some(encoded)`, or `None` for a kind violation and
    /// for a value the payload's limits do not admit. `truncated` is set where a limit was met: a
    /// text or a sequence cut, a value left out.
    pub(crate) fn encode_value(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        value: Oop,
        kind: Kind,
        truncated: &mut bool,
    ) -> Attempt<Option<Oop>> {
        let room = interp.exported_mut().carried.position();
        // An unset field is `nil`, a completed value admissible under every kind.
        if is_nil(interp, value) {
            return Ok(Ok(Some(value)));
        }
        if !room && kind != Kind::Projection {
            *truncated = true;
            return Ok(Ok(None));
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
            // ADR-016 §3: a value as itself where admissible, otherwise a fresh
            // `ProjectedDescription` through the object's class's projection. Never a violation:
            // a description is always explicit (its marks), so delivery stays typed.
            Kind::Projection => {
                let encoded = if room {
                    self.encode_projection_field(interp, heap, process, value)
                } else {
                    self.left_out(interp, heap, process, value, Excess::Nodes)
                };
                return Ok(Ok(Some(attempt!(encoded))));
            }
        };
        if !ok {
            return Ok(Ok(None));
        }
        let carried = attempt!(self.carry(interp, heap, process, value));
        *truncated |= carried.is_err();
        Ok(Ok(carried.ok()))
    }

    /// A completed text: itself — copied out of an aborted attempt's chunks at an abort boundary
    /// —, or a fresh copy cut on a character boundary to `text_bytes`, and to what the payload's
    /// bytes leave.
    pub(crate) fn encode_text(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        text: Oop,
        truncated: &mut bool,
    ) -> Attempt<Option<Oop>> {
        if heap.bytes(text).len() <= self.limits.text_bytes
            && let Ok(text) = attempt!(self.carry(interp, heap, process, text))
        {
            return Ok(Ok(Some(text)));
        }
        let left = interp.exported().carried.bytes_left();
        let cut = text_prefix(heap.bytes(text), left.min(self.limits.text_bytes)).to_vec();
        *truncated = true;
        let cut = attempt!(self.fresh_byte_value(interp, heap, process, w::STRING, &cut));
        Ok(Ok(attempt!(self.carry(interp, heap, process, cut)).ok()))
    }

    /// Whether `value` is what a `#boundedSequence` declares (§19.11.4), as for a restart's
    /// declaration: an array literal or a read-only Array. Any other object with pointer slots — an
    /// Interval, a Point, an Association, a transfer unit — is no sequence of its slots, and
    /// exporting them as one would present a wrong value as faithful (§19.11.7).
    pub(crate) fn is_sequence(&self, interp: &Interpreter, heap: &Heap, value: Oop) -> bool {
        declarations::is_sequence(interp, heap, value)
    }

    /// A sequence of admissible elements ([`is_sequence`](Self::is_sequence)): a fresh
    /// read-only Array of at most `sequence_len` of them, each copied out of an aborted attempt's
    /// chunks at an abort boundary.
    fn encode_sequence(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        sequence: Oop,
        truncated: &mut bool,
    ) -> Attempt<Option<Oop>> {
        if !self.is_sequence(interp, heap, sequence) {
            return Ok(Ok(None));
        }
        let len = heap.len(sequence);
        let kept = len.min(self.limits.sequence_len);
        if kept < len {
            *truncated = true;
        }
        let pins = Pins::open(interp);
        let source = pins.hold(interp, sequence);
        let result = (|| -> Attempt<Option<Oop>> {
            let mut elements = Vec::with_capacity(kept);
            for i in 0..kept {
                let element = heap.slot(pins.get(interp, source), i);
                if !self.is_any(interp, heap, element) {
                    return Ok(Ok(None));
                }
                let room = interp.exported_mut().carried.position();
                let carried = attempt!(self.carry(interp, heap, process, element));
                let (true, Ok(element)) = (room, carried) else {
                    *truncated = true;
                    return Ok(Ok(None));
                };
                elements.push(pins.hold(interp, element));
            }
            let copy = match self.array(interp, heap, process, kept)? {
                Ok(copy) => copy,
                Err(e) => return Ok(Err(e)),
            };
            for (i, &element) in elements.iter().enumerate() {
                self.placement()
                    .fill(heap, copy, i, pins.get(interp, element))?;
            }
            heap.set_tag(copy, Tag::VALUE);
            Ok(Ok(Some(copy)))
        })();
        pins.release(interp);
        result
    }
}

/// The longest prefix of the UTF-8 `text` of at most `end` bytes that ends with a character.
pub(crate) fn text_prefix(text: &[u8], mut end: usize) -> &[u8] {
    if end >= text.len() {
        return text;
    }
    while end > 0 && text[end] & 0xC0 == 0x80 {
        end -= 1;
    }
    &text[..end]
}

/// A fresh Array of `len` nils allocated with `AllocationClass::Reporting` where `placement`
/// says: in the process's current allocation domain, or outside the aborted attempt's chunks.
pub(crate) fn reporting_array(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    len: usize,
    placement: Placement,
) -> Attempt<Oop> {
    if let Err(e) = reporting_check() {
        return Ok(Err(e));
    }
    let class = array_class(interp)?;
    let request = match placement.request(
        interp,
        process,
        AllocRequest::pointers(class, len).in_class(AllocationClass::Reporting),
    ) {
        Ok(request) => request,
        Err(VmError::AllocFault(_)) => return Ok(Err(Exhausted)),
        Err(e) => return Err(e),
    };
    reporting(interp.alloc(heap, process, request))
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
pub(crate) fn named_slot_count(heap: &Heap, class: Oop) -> Result<usize, VmError> {
    let format = rt_int(heap, class, class_object::FORMAT)?;
    Ok(class_object::decode(format).map_or(0, |(_, named)| named as usize))
}

/// Encodes `exception` for `recipient` (ADR-011 F.2; ADR-019 L.3 for
/// [`Recipient::AbortBoundary`], see the module documentation). `Ok(Encoded::Minimal)` when a
/// Reporting allocation fails or the fault hook fires; `Ok(Encoded::Retry)` at an abort boundary
/// whose read through the attempt's mode could not be made consistent, `Ok(Encoded::Exhausted)`
/// at one whose read could not join the read set (ADR-020 F.6); `Err` for a broken layout. The
/// exception and its cause chain are rooted across the allocations. Its allocations go where
/// [`Placement::of`] the recipient says: outside the attempt at an abort boundary.
pub fn encode(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    exception: Oop,
    recipient: Recipient,
    limits: &Limits,
) -> Result<Encoded, VmError> {
    encode_placed(
        interp,
        heap,
        process,
        exception.into(),
        recipient,
        limits,
        Placement::of(recipient),
    )
}

/// [`encode`] with its allocations placed by `placement` (ADR-020 F.2, F.5; slice WS-X2.1): a
/// closed child's boundary — a layer's, a member's — asks for [`Placement::CurrentLabel`], the
/// enclosing label's chunks or the member's report label, which the boundary made the worker's
/// current allocation frame. At an abort boundary the boundary verdicts of the export's checks
/// join the witness log of the record `process` runs in (D.3: a family member's keeps them).
///
/// With an offer the description has it as its lapsed offer (§19.12.11). One that cannot be
/// described costs the description nothing but a mark, and the minimal record has the flag for it
/// (§27.6.4).
pub fn encode_placed(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    failed: Failed,
    recipient: Recipient,
    limits: &Limits,
    placement: Placement,
) -> Result<Encoded, VmError> {
    let mut minimal = minimal_failure(Reason::EncodingExhaustion, process.pid);
    if !failed.offer.is_null() {
        minimal = minimal.with_flag(mt_ledger::flags::OFFER_OMITTED);
    }
    let minimal = Encoded::Minimal(minimal);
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
    let mut conflict = None;
    let mut current = pins.hold(interp, failed.exception);
    let offer = (!failed.offer.is_null()).then(|| pins.hold(interp, failed.offer));
    let mut summary = None;
    let mut depth_limit: usize = usize::from(limits.causal_depth);
    let mut position = 0usize;
    let mut withheld = false;
    let mut nested: Vec<Nested> = Vec::new();
    let mut body = None;
    let mut given = None;
    loop {
        let current_oop = pins.get(interp, current);
        if seen.iter().any(|&h| pins.get(interp, h) == current_oop) {
            chain_truncated = true;
            break;
        }
        seen.push(current);
        let mut encoder = Encoder::new(interp, recipient, limits, placement);
        let offer = offer.filter(|_| position == 0);
        let encoded = match offer {
            None if position > 0 => {
                encode_cause(interp, heap, process, &pins, &mut encoder, current, given)
            }
            None => encode_one(interp, heap, process, &mut encoder, current_oop),
            Some(offer) => encode_offering(
                interp,
                heap,
                process,
                &pins,
                &mut encoder,
                current,
                offer,
                &mut summary,
            ),
        };
        encoder.record_verdicts(process);
        if encoder.conflict.is_some() {
            conflict = encoder.conflict;
            break;
        }
        match encoded {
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
        // Nothing more is read of an exception that may not be read, its causes neither.
        if encoder.withheld {
            withheld = true;
            chain_truncated = true;
            break;
        }
        let current_oop = pins.get(interp, current);
        let class = interp.class_of(heap, current_oop)?;
        let cause = if named_slot_count(heap, class)? > exception_object::CAUSE {
            encoder.field(interp, heap, process, current_oop, exception_object::CAUSE)?
        } else {
            Some(interp.nil())
        };
        if encoder.conflict.is_some() {
            conflict = encoder.conflict;
            break;
        }
        // A cause that cannot be read ends the chain, which says it was cut.
        let Some(cause) = cause else {
            chain_truncated = true;
            break;
        };
        if is_nil(interp, cause) || !cause.is_reference() {
            break;
        }
        if position >= depth_limit {
            chain_truncated = true;
            break;
        }
        // §19.11.5: "Extraction must respect the source execution's valid access". An exception can hold
        // the reference to a cause that its process may not read: one in storage that is lent, or one of
        // another process. It ends the chain like a cause that cannot be read, and nothing of it is told,
        // not even its class. The failure of a scope also has a description of its body's failure, made when
        // that could be told (§10.8), and this stands in the exception's place.
        if !encoder.readable(interp, heap, process, cause) {
            if encoder.conflict.is_none() {
                let failure = pins.get(interp, current);
                body = failure_of_body(interp, heap, process, &mut encoder, failure)?
                    .map(|body| pins.hold(interp, body));
            }
            chain_truncated = body.is_none();
            conflict = encoder.conflict;
            break;
        }
        position += 1;
        let cause = pins.hold(interp, cause);
        let failure = pins.get(interp, current);
        given = offer_of_body(interp, heap, process, &mut encoder, failure)?
            .map(|offer| pins.hold(interp, offer));
        if encoder.conflict.is_some() {
            conflict = encoder.conflict;
            break;
        }
        current = cause;
    }
    // The causes in order: the chain's, the children's, the cancellation.
    let mut causes: Vec<usize> = descriptions.iter().skip(1).copied().collect();
    if let Some(body) = body
        && conflict.is_none()
        && matches!(outcome, Ok(Ok(())))
    {
        let mut encoder = Encoder::new(interp, recipient, limits, placement);
        let kept = description_among_causes(interp, heap, process, &pins, &mut encoder, body);
        encoder.record_verdicts(process);
        conflict = encoder.conflict;
        outcome = kept.map(|kept| {
            kept.map(|kept| {
                chain_truncated |= kept.is_none();
                causes.extend(kept);
            })
        });
    }
    // The child failures of the exception and then of the causes that were read, in one payload.
    if conflict.is_none() && matches!(outcome, Ok(Ok(()))) {
        let read = descriptions.len() - usize::from(withheld);
        let mut encoder = Encoder::new(interp, recipient, limits, placement);
        let mut children = ChildFailures::new(limits);
        for (k, &exception) in seen[..read].iter().enumerate() {
            let mut own = Vec::new();
            let left_out = children.of(
                interp,
                heap,
                process,
                &pins,
                &mut encoder,
                exception,
                if k == 0 { &mut causes } else { &mut own },
            );
            match left_out {
                Ok(Ok(cut)) if k == 0 => chain_truncated |= cut,
                Ok(Ok(cut)) if cut || !own.is_empty() => nested.push(Nested {
                    description: descriptions[k],
                    causes: own,
                    cut,
                }),
                Ok(Ok(_)) => {}
                Ok(Err(e)) => outcome = Ok(Err(e)),
                Err(e) => outcome = Err(e),
            }
            if encoder.conflict.is_some() || !matches!(outcome, Ok(Ok(()))) {
                break;
            }
        }
        encoder.record_verdicts(process);
        conflict = encoder.conflict;
    }
    if limits.cancelled && conflict.is_none() && matches!(outcome, Ok(Ok(()))) {
        outcome =
            cancellation_cause(interp, heap, process, &pins, limits, placement).map(|encoded| {
                encoded.map(|handle| {
                    descriptions.push(handle);
                    causes.push(handle);
                })
            });
    }
    // The summary tells of no cause: those are the description's.
    if let Some(summary) = summary {
        if chain_truncated || !causes.is_empty() {
            let summary = pins.get(interp, summary);
            placement.fill(heap, summary, fd::TRUNCATED, interp.true_object())?;
        }
        descriptions.push(summary);
    }
    let result = match (conflict, outcome) {
        (Some(Conflict::Exhausted), _) => Ok(Encoded::Exhausted),
        (Some(conflict), _) => Ok(Encoded::Retry(conflict)),
        (None, Ok(Ok(()))) => finish_chain(
            interp,
            heap,
            process,
            &pins,
            &descriptions,
            &causes,
            &nested,
            chain_truncated,
            placement,
        )
        .map(|r| r.map_or(minimal, Encoded::Description)),
        (None, Ok(Err(Exhausted))) => Ok(minimal),
        (None, Err(e)) => Err(e),
    };
    *interp.exported_mut() = mt_interp::ExportedValues::default();
    pins.release(interp);
    result
}

/// [`encode_one`] of the cause behind `exception`, with its lapsed offer: the one `given`, which a scope
/// failure has for the failure of its body (§10.8), or else the one that the exception holds, for example
/// one that it brought from a transaction. The failure itself has the offer made at the boundary that it crosses; an earlier one
/// survives with a cause (§19.12.11, §19.11.9).
fn encode_cause(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    pins: &Pins,
    encoder: &mut Encoder<'_>,
    exception: usize,
    given: Option<usize>,
) -> Attempt<(Oop, Option<usize>)> {
    let source = pins.get(interp, exception);
    let (description, causal_limit) = attempt!(encode_one(interp, heap, process, encoder, source));
    if encoder.conflict.is_some() {
        return Ok(Ok((description, causal_limit)));
    }
    let description = pins.hold(interp, description);
    let source = pins.get(interp, exception);
    let class = interp.class_of(heap, source)?;
    let held = if let Some(given) = given {
        Some(pins.get(interp, given))
    } else if named_slot_count(heap, class)? > exception_object::LAPSED_OFFER {
        encoder.field(
            interp,
            heap,
            process,
            source,
            exception_object::LAPSED_OFFER,
        )?
    } else {
        None
    };
    // The mark of an omitted offer, or a description that the runtime has made: the field can hold
    // anything that reflection has put there.
    let made = |offer: &Oop| {
        *offer == interp.true_object()
            || is_well_known(interp, heap, *offer, w::OFFER_DESCRIPTION)
                && heap.tag(*offer) == Tag::VALUE
    };
    if let Some(offer) = held.filter(made) {
        let offer = pins.hold(interp, offer);
        let offer = attempt!(offers::again(interp, heap, process, encoder, offer));
        let description = pins.get(interp, description);
        (encoder.placement()).fill(heap, description, fd::LAPSED_OFFER, offer)?;
    }
    Ok(Ok((pins.get(interp, description), causal_limit)))
}

/// [`encode_one`] of the exception behind `exception`, with the offer behind `offer` described in the
/// description's `LAPSED_OFFER` within the same payload; `summary` is set to its summary, which the
/// caller finishes with the other descriptions. The rows of the restarts come before everything
/// else, so that no large payload takes their place: the offer is made whatever becomes of the
/// summary (§19.12.3).
#[allow(clippy::too_many_arguments)]
fn encode_offering(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    pins: &Pins,
    encoder: &mut Encoder<'_>,
    exception: usize,
    offer: usize,
    summary: &mut Option<usize>,
) -> Attempt<(Oop, Option<usize>)> {
    let source = pins.get(interp, exception);
    let made = pins.get(interp, offer);
    if is_well_known(interp, heap, made, w::OFFER_DESCRIPTION) {
        // A live offer that has lapsed was described when it was posted (`mt_interp::channels`).
        // That is at the body of a process only, so no rollback discards it.
        debug_assert!(!matches!(
            encoder.recipient,
            Recipient::AbortBoundary { .. }
        ));
        let (description, causal_limit) =
            attempt!(encode_one(interp, heap, process, encoder, source));
        let made = pins.get(interp, offer);
        (encoder.placement()).fill(heap, description, fd::LAPSED_OFFER, made)?;
        return Ok(Ok((description, causal_limit)));
    }
    let restarts = offers::restarts(interp, heap, process, pins, encoder, offer)?;
    let source = pins.get(interp, exception);
    let (description, causal_limit) = attempt!(encode_one(interp, heap, process, encoder, source));
    let description = pins.hold(interp, description);
    let mut offered = None;
    if let Ok(restarts) = restarts
        && encoder.conflict.is_none()
        && let Ok(offer) =
            offers::describe(interp, heap, process, pins, encoder, exception, &restarts)?
    {
        offered = Some(offer.description);
        *summary = Some(offer.summary);
    }
    let description = pins.get(interp, description);
    if encoder.conflict.is_none() {
        let lapsed = offered.map_or(interp.true_object(), |offer| pins.get(interp, offer));
        (encoder.placement()).fill(heap, description, fd::LAPSED_OFFER, lapsed)?;
    }
    Ok(Ok((description, causal_limit)))
}

/// The [`mt_interp::executor::FailureEncoder`] settlement runs at result assembly (ADR-011 F.2,
/// C.3; installed by [`crate::install`]): [`encode`] of the producer's unhandled exception, with
/// what the producer offered, for repeated observation with the default [`Limits`], naming `origin`
/// where given (slice WS-K96), and retaining the producer's cancellation when that was under way,
/// `cancelled` (§8.9; slice NF1); `None` when only the minimal record can be published (the executor
/// packs it into the handle's `OUTCOME`, §27.6.4).
pub fn encode_for_publication(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    failed: Failed,
    origin: Option<u64>,
    cancelled: bool,
) -> Result<Option<Oop>, VmError> {
    let limits = Limits {
        origin,
        cancelled,
        children: true,
        ..Limits::default()
    };
    match encode_placed(
        interp,
        heap,
        process,
        failed,
        Recipient::Repeated,
        &limits,
        Placement::Producer,
    )? {
        Encoded::Description(description) => Ok(Some(description)),
        // A retry and a witness exhaustion are an attempt's only (ADR-019 L.3, ADR-020 F.6), and a
        // settlement exports after the attempt of a fatal end was rolled back (B.7): `Plain`
        // reads, which never ask for either.
        Encoded::Minimal(_) | Encoded::Retry(_) | Encoded::Exhausted => Ok(None),
    }
}

/// The description of the process's cancellation among the causes of the failure that ended it
/// (§8.9; [`Limits::cancelled`]): its handle in `pins`.
fn cancellation_cause(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    pins: &Pins,
    limits: &Limits,
    placement: Placement,
) -> Attempt<usize> {
    let name = sym(interp, heap, process, "CancellationDescription")?;
    let name = pins.hold(interp, name);
    let draft = Draft {
        tag: name,
        schema: None,
        class_name: name,
        typed: false,
        message_text: None,
        fields: Vec::new(),
        omitted: false,
        truncated: false,
        summary: None,
    };
    let origin = limits.origin.unwrap_or(process.pid);
    Ok(
        build_description(interp, heap, process, pins, &draft, placement, origin)?
            .map(|description| pins.hold(interp, description)),
    )
}

/// What the child failures of a structured failure among the exception's causes bring into the
/// description of that cause: handles of the description and of its own causes, and whether some are
/// left out.
struct Nested {
    description: usize,
    causes: Vec<usize>,
    cut: bool,
}

/// Installs the root's `CAUSES` array — `causes`, in order —, gives every other description this
/// export built the causes that `nested` has for it, none of them another link of the chain, which is flat,
/// and freezes all of `descriptions`, the root first. `Ok(None)` when a Reporting allocation failed.
#[allow(clippy::too_many_arguments)]
fn finish_chain(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    pins: &Pins,
    descriptions: &[usize],
    causes: &[usize],
    nested: &[Nested],
    chain_truncated: bool,
    placement: Placement,
) -> Result<Option<Oop>, VmError> {
    let Ok(array) = reporting_array(interp, heap, process, causes.len(), placement)? else {
        return Ok(None);
    };
    let causes_h = pins.hold(interp, array);
    let mut arrays = Vec::with_capacity(nested.len());
    for link in nested {
        let len = link.causes.len();
        let Ok(array) = reporting_array(interp, heap, process, len, placement)? else {
            return Ok(None);
        };
        arrays.push(pins.hold(interp, array));
    }
    let Ok(empty) = reporting_array(interp, heap, process, 0, placement)? else {
        return Ok(None);
    };
    heap.set_tag(empty, Tag::VALUE);
    let array = pins.get(interp, causes_h);
    // Every target is an object of this export, allocated under `placement` (C.11: `fill`).
    for (k, &handle) in causes.iter().enumerate() {
        placement.fill(heap, array, k, pins.get(interp, handle))?;
    }
    for &handle in &descriptions[1..] {
        placement.fill(heap, pins.get(interp, handle), fd::CAUSES, empty)?;
    }
    for (link, array) in nested.iter().zip(arrays) {
        let (description, array) = (pins.get(interp, link.description), pins.get(interp, array));
        for (k, &handle) in link.causes.iter().enumerate() {
            placement.fill(heap, array, k, pins.get(interp, handle))?;
        }
        heap.set_tag(array, Tag::VALUE);
        placement.fill(heap, description, fd::CAUSES, array)?;
        if link.cut {
            placement.fill(heap, description, fd::TRUNCATED, interp.true_object())?;
        }
    }
    heap.set_tag(array, Tag::VALUE);
    let root = pins.get(interp, descriptions[0]);
    placement.fill(heap, root, fd::CAUSES, array)?;
    if chain_truncated {
        placement.fill(heap, root, fd::TRUNCATED, interp.true_object())?;
    }
    for &handle in descriptions {
        let d = pins.get(interp, handle);
        heap.set_tag(d, Tag::VALUE);
    }
    Ok(Some(root))
}

/// A description under construction: every oop as a [`Pins`] handle of the frame of
/// [`encode_one`], so that allocations in between cannot stale it.
pub(crate) struct Draft {
    pub(crate) tag: usize,
    pub(crate) schema: Option<usize>,
    pub(crate) class_name: usize,
    pub(crate) typed: bool,
    pub(crate) message_text: Option<usize>,
    /// `(name, encoded value)` handle pairs.
    pub(crate) fields: Vec<(usize, usize)>,
    pub(crate) omitted: bool,
    pub(crate) truncated: bool,
    /// For the summary of an offer.
    pub(crate) summary: Option<Summary>,
}

/// What the summary of an offer says that no other description does (§19.12.3; ADR-041 H.2).
pub(crate) struct Summary {
    /// The exact class of the exception, always.
    pub(crate) class: usize,
    /// The names of the fields that carry an alternative in the place of their value.
    pub(crate) withheld: Vec<usize>,
    /// The reason of a fallback summary, which has no field.
    pub(crate) fallback: Option<Fallback>,
}

/// Why a summary has no field: the `REASON` of the description.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fallback {
    /// The class has no escape schema.
    NoSchema,
    /// A field may not be in a summary, and its schema names no alternative.
    Withheld,
    /// A field does not fit the limits, and its schema names no alternative.
    TooLarge,
}

impl Fallback {
    /// The Symbol; `FailureDescription >> reason` in the corpus names them.
    pub(crate) fn symbol(self) -> &'static str {
        match self {
            Fallback::NoSchema => "noSchema",
            Fallback::Withheld => "withheldField",
            Fallback::TooLarge => "tooLarge",
        }
    }
}

/// Encodes one exception of the chain into an unfrozen description whose `CAUSES` slot is `nil`
/// (the caller fills the root's). Answers the description and the schema's causal limit — `nil`
/// in place of the description once a conflict ended the export (`Encoder::conflict`), which
/// the caller checks first and delivers nothing of (ADR-019 L.3).
///
/// **Access is judged here** (§19.11.5: "Access is judged when the failure is described"), with the
/// authority of the process that encodes. An exception that it may no longer read, because a cleanup block
/// has returned the borrow that the exception lies in, is described by its class alone: the protected type
/// tag or the class name, `#descriptive`, `OMITTED`, and `TRUNCATED` for the causes that nobody looks for.
/// One that lies in a shared region may be lent away at any allocation here, and is described so then too.
/// The class is that of the object's header, which its allocation has written and nothing changes; every
/// send to the object reads it before any question of access. No slot of the exception is read.
///
/// Under [`Mode::Summary`] it is the summary of an offer (§19.12.3): never typed, with the class of
/// the exception, and with a field that may not be in it replaced by the alternative its schema names;
/// where one has none, no field at all ([`Fallback`]).
pub(crate) fn encode_one(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    encoder: &mut Encoder<'_>,
    exception: Oop,
) -> Attempt<(Oop, Option<usize>)> {
    // The fields are read by trusted access, hence the question first. An attempt's view must contain the
    // event that last gave the storage back, too (§3.4.1; ADR-019 C.2), or the attempt retries.
    encoder.withheld = !encoder.readable(interp, heap, process, exception);
    if encoder.conflict.is_some() {
        return Ok(Ok((interp.nil(), None)));
    }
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
        summary: None,
    };
    let summary = encoder.mode == Mode::Summary;
    draft.summary = summary.then(|| Summary {
        class: class_h,
        withheld: Vec::new(),
        fallback: schema_h.is_none().then_some(Fallback::NoSchema),
    });
    let mut causal_limit = None;
    let mark = interp.exported().carried.mark();
    let filled: Attempt<()> = (|| {
        if encoder.withheld {
            return Ok(Ok(()));
        }
        // `messageText` by position (slot 0 of every Exception): the description's own copy.
        if named_slots > exception_object::MESSAGE_TEXT {
            let slot = exception_object::MESSAGE_TEXT;
            match encoder.field(interp, heap, process, exception, slot)? {
                Some(text) if encoder.is_text(interp, heap, text) => {
                    match encoder.encode_text(interp, heap, process, text, &mut draft.truncated)? {
                        Ok(Some(encoded)) => draft.message_text = Some(pins.hold(interp, encoded)),
                        Ok(None) => draft.omitted = true,
                        Err(e) => return Ok(Err(e)),
                    }
                }
                // Something that is no text says nothing here; it is missed where it could not be read.
                Some(other) => {
                    draft.omitted |=
                        other.is_reference() && !encoder.readable(interp, heap, process, other);
                }
                None => draft.omitted = true,
            }
        }
        let Some(schema_h) = schema_h else {
            return Ok(Ok(()));
        };
        let schema = pins.get(interp, schema_h);
        draft.tag = pins.hold(interp, rt_slot(heap, schema, es::TAG_NAME)?);
        let delivery = rt_slot(heap, schema, es::DELIVERY)?;
        draft.typed = !summary && symbol_is(heap, delivery, b"typed");
        if let Some(limit) = rt_slot(heap, schema, es::CAUSAL_LIMIT)?.small_integer_value() {
            causal_limit = usize::try_from(limit).ok();
        }
        // Declared omissions: not read; the description records that it is incomplete.
        let omissions = rt_slot(heap, schema, es::OMISSIONS)?;
        if !is_nil(interp, omissions) {
            for i in 0..heap.len(omissions) {
                let pair = rt_slot(heap, omissions, i)?;
                let name = rt_slot(heap, pair, 0)?;
                if !runtime_handled(heap, name) {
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
        let kind_of = |heap: &Heap, schema: Oop, i: usize| -> Result<Option<Kind>, VmError> {
            let pair = rt_slot(heap, rt_slot(heap, schema, es::FIELDS)?, i)?;
            Ok(Kind::parse(heap, rt_slot(heap, pair, 1)?))
        };
        // The projections last (the module's text).
        let mut order = Vec::with_capacity(count);
        for projected in [false, true] {
            for i in 0..count {
                if (kind_of(heap, schema, i)? == Some(Kind::Projection)) == projected {
                    order.push(i);
                }
            }
        }
        let mut encoded_fields = Vec::with_capacity(count);
        for i in order {
            // The exception itself may be refused after an allocation: nothing more is read of it, and
            // nothing is told of what was (below).
            let exception = pins.get(interp, exception_h);
            encoder.withheld = !encoder.still_readable(interp, heap, process, exception);
            // A read that could not be made consistent ends the export (ADR-019 L.3): the
            // attempt retries, and nothing more is read or built.
            if encoder.conflict.is_some() || encoder.withheld {
                break;
            }
            let schema = pins.get(interp, schema_h);
            let fields = rt_slot(heap, schema, es::FIELDS)?;
            let pair = rt_slot(heap, fields, i)?;
            let name = rt_slot(heap, pair, 0)?;
            let kind = kind_of(heap, schema, i)?;
            let (class, exception) = (pins.get(interp, class_h), pins.get(interp, exception_h));
            // A field that cannot be read is a violation, never a silent omission (§19.11.6).
            let value = match slot_index_of(interp, heap, class, name)? {
                Some(slot) if slot < named_slots => {
                    encoder.field(interp, heap, process, exception, slot)?
                }
                _ => None,
            };
            let name_h = pins.hold(interp, name);
            let value_h = value.map(|value| pins.hold(interp, value));
            let mark = interp.exported().carried.mark();
            let mut cut = false;
            let mut encoded = None;
            if let (Some(kind), Some(value)) = (kind, value) {
                encoded =
                    attempt!(encoder.encode_value(interp, heap, process, value, kind, &mut cut));
            }
            if encoded.is_none()
                && kind == Some(Kind::SurvivingReference)
                && let Some(value) = value_h
            {
                let (schema, value) = (pins.get(interp, schema_h), pins.get(interp, value));
                encoded = attempt!(carried_description(
                    interp, heap, process, encoder, schema, value, &mut cut
                ));
            }
            draft.truncated |= cut && (encoded.is_some() || !summary);
            if encoded.is_none() {
                // A violation, or a value beyond the limits, counts nothing.
                interp.exported_mut().carried.back_to(mark);
                let Some(summary) = &mut draft.summary else {
                    // Descriptive fallback with the field omitted (§19.11.6, §19.8).
                    draft.omitted = true;
                    draft.typed = false;
                    continue;
                };
                let field = (pins.get(interp, schema_h), pins.get(interp, name_h), kind);
                let value = value_h.map(|value| pins.get(interp, value));
                encoded = attempt!(offers::alternative(
                    interp, heap, process, encoder, field, value
                ));
                if encoded.is_none() {
                    summary.fallback = Some(if cut {
                        Fallback::TooLarge
                    } else {
                        Fallback::Withheld
                    });
                    encoded_fields.clear();
                    break;
                }
                summary.withheld.push(name_h);
            }
            if let Some(encoded) = encoded {
                encoded_fields.push((i, name_h, pins.hold(interp, encoded)));
            }
        }
        encoded_fields.sort_unstable_by_key(|&(i, ..)| i);
        draft.fields = (encoded_fields.into_iter())
            .map(|(_, name, value)| (name, value))
            .collect();
        Ok(Ok(()))
    })();
    // §19.11.5: of an exception that may no longer be read, from the start or halfway, its type tag or its
    // class name, and that the description is incomplete.
    if encoder.withheld && matches!(filled, Ok(Ok(()))) {
        interp.exported_mut().carried.back_to(mark);
        draft.message_text = None;
        draft.fields.clear();
        (draft.typed, draft.omitted, draft.truncated) = (false, true, false);
        if let Some(schema_h) = schema_h {
            let tag = rt_slot(heap, pins.get(interp, schema_h), es::TAG_NAME)?;
            draft.tag = pins.hold(interp, tag);
        }
        // A summary has a class reference too, and no field in the place of those it does not have.
        if let Some(summary) = &mut draft.summary {
            summary.withheld.clear();
            summary.fallback.get_or_insert(Fallback::Withheld);
        }
    }
    let result = match filled {
        // The export retries (ADR-019 L.3; `encode` delivers nothing of it): no description is
        // built for a view the attempt cannot keep.
        Ok(Ok(())) if encoder.conflict.is_some() => Ok(Ok(interp.nil())),
        Ok(Ok(())) => {
            let origin = encoder.limits.origin.unwrap_or(process.pid);
            build_description(
                interp,
                heap,
                process,
                &pins,
                &draft,
                encoder.placement(),
                origin,
            )
        }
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

/// Allocates and fills a `FailureDescription` from `draft` (unfrozen; `CAUSES` `nil`) where
/// `placement` says, naming `origin` as the pid where the failure arose.
pub(crate) fn build_description(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    pins: &Pins,
    draft: &Draft,
    placement: Placement,
    origin: u64,
) -> Attempt<Oop> {
    let Some(class) = interp.well_known_class(w::FAILURE_DESCRIPTION) else {
        return Err(VmError::MissingClass("FailureDescription"));
    };
    // The fields array: `(name, value)` pairs, each a read-only 2-slot Array; `nil` for a
    // schemaless class (no payload, §33.3) and a fallback summary (§19.12.3).
    let fallback = draft.summary.as_ref().and_then(|summary| summary.fallback);
    let fields_h = if draft.schema.is_none() || fallback.is_some() {
        None
    } else {
        let fields = match reporting_array(interp, heap, process, draft.fields.len(), placement)? {
            Ok(a) => a,
            Err(e) => return Ok(Err(e)),
        };
        let fields_h = pins.hold(interp, fields);
        for (k, &(name_h, value_h)) in draft.fields.iter().enumerate() {
            let pair = match reporting_array(interp, heap, process, 2, placement)? {
                Ok(a) => a,
                Err(e) => return Ok(Err(e)),
            };
            // The pairs and the fields array are this export's (C.11: `fill`).
            placement.fill(heap, pair, 0, pins.get(interp, name_h))?;
            placement.fill(heap, pair, 1, pins.get(interp, value_h))?;
            heap.set_tag(pair, Tag::VALUE);
            placement.fill(heap, pins.get(interp, fields_h), k, pair)?;
        }
        heap.set_tag(pins.get(interp, fields_h), Tag::VALUE);
        Some(fields_h)
    };
    let withheld_h = match &draft.summary {
        None => None,
        Some(summary) => {
            let len = summary.withheld.len();
            let names = attempt!(reporting_array(interp, heap, process, len, placement));
            for (k, &name) in summary.withheld.iter().enumerate() {
                placement.fill(heap, names, k, pins.get(interp, name))?;
            }
            heap.set_tag(names, Tag::VALUE);
            Some(pins.hold(interp, names))
        }
    };
    let reason_h = match fallback {
        None => None,
        Some(fallback) => {
            let reason = sym(interp, heap, process, fallback.symbol())?;
            Some(pins.hold(interp, reason))
        }
    };
    let delivery = match (draft.typed, fallback) {
        (true, _) => "typed",
        (false, None) => "descriptive",
        (false, Some(_)) => "fallback",
    };
    let delivery = sym(interp, heap, process, delivery)?;
    let delivery_h = pins.hold(interp, delivery);
    if let Err(e) = reporting_check() {
        return Ok(Err(e));
    }
    let request = match placement.request(
        interp,
        process,
        AllocRequest::pointers(class, fd::SLOT_COUNT).in_class(AllocationClass::Reporting),
    ) {
        Ok(request) => request,
        Err(VmError::AllocFault(_)) => return Ok(Err(Exhausted)),
        Err(e) => return Err(e),
    };
    let description = match reporting(interp.alloc(heap, process, request))? {
        Ok(oop) => oop,
        Err(e) => return Ok(Err(e)),
    };
    let nil = interp.nil();
    let get = |h: Option<usize>| h.map_or(nil, |h| pins.get(interp, h));
    // The description is this export's own allocation (C.11: `fill`).
    let fill =
        |heap: &mut Heap, slot: usize, value: Oop| placement.fill(heap, description, slot, value);
    fill(heap, fd::TAG, pins.get(interp, draft.tag))?;
    fill(heap, fd::SCHEMA, get(draft.schema))?;
    fill(heap, fd::CLASS_NAME, pins.get(interp, draft.class_name))?;
    fill(heap, fd::DELIVERY, pins.get(interp, delivery_h))?;
    fill(heap, fd::MESSAGE_TEXT, get(draft.message_text))?;
    fill(heap, fd::FIELDS, get(fields_h))?;
    fill(heap, fd::CAUSES, nil)?;
    fill(heap, fd::OMITTED, interp.boolean(draft.omitted))?;
    fill(heap, fd::TRUNCATED, interp.boolean(draft.truncated))?;
    fill(heap, fd::REASON, get(reason_h))?;
    fill(heap, fd::ORIGIN, small(mt_core::Pid(origin).as_small()))?;
    fill(heap, fd::LAPSED_OFFER, nil)?;
    let class = draft.summary.as_ref().map(|summary| summary.class);
    fill(heap, fd::EXCEPTION_CLASS, get(class))?;
    fill(heap, fd::WITHHELD, get(withheld_h))?;
    Ok(Ok(description))
}

/// Reconstructs `description` for the observing `process` (ADR-011 F.3): a fresh typed
/// exception for a `#typed` description with a schema — allocated in the observer's current
/// allocation domain, recorded [`NonResumable::Reconstructed`] —, the description itself
/// otherwise, and also when the reconstruction cannot be allocated.
pub fn reconstruct(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    description: Oop,
) -> Result<Reconstructed, VmError> {
    let rebuild = Rebuild {
        placement: Placement::Producer,
        alloc_class: AllocationClass::Application,
        kind: NonResumable::Reconstructed,
    };
    let pins = Pins::open(interp);
    let description_h = pins.hold(interp, description);
    let rebuilt = reconstruct_in(interp, heap, process, description, rebuild);
    let description = pins.get(interp, description_h);
    pins.release(interp);
    Ok(match rebuilt? {
        Rebuilt::Typed(exception) => Reconstructed::Typed(exception),
        Rebuilt::Descriptive | Rebuilt::Unsupported | Rebuilt::Exhausted => {
            Reconstructed::Descriptive(description)
        }
    })
}

/// Whether `process` may read `object`, which a failure of its is about, now (§19.11.5): what
/// `Encoder::readable` says, there with its reasons. The conflict where the attempt that `process` runs has
/// to begin again: the export ends, and nothing is said of the object.
pub fn may_read(
    interp: &Interpreter,
    heap: &Heap,
    process: &mut Process,
    object: Oop,
) -> Result<bool, Conflict> {
    let read =
        || mt_interp::local_grants::resolve_object_of(interp, heap, process, object, Access::Read);
    match mt_authority::judged_at_once(read) {
        Ok(_) => Ok(true),
        Err(AccessFault::Conflict(conflict)) => Err(conflict),
        Err(AccessFault::Turn) => {
            if let Some(attempt) = process.attempt.as_deref_mut() {
                attempt.witness.give_up();
            }
            Err(Conflict::Exhausted)
        }
        Err(_) => Ok(false),
    }
}

/// The tag an export of `exception` carries (§19.11.2, §33.3): the tag name of its exact class's
/// escape schema, or the class name for a class without one — a Symbol either way, held by the
/// class or its schema, so no rollback discards it (ADR-019 L.6–L.7). Allocates nothing.
pub fn tag_of(interp: &Interpreter, heap: &Heap, exception: Oop) -> Result<Oop, VmError> {
    let class = interp.class_of(heap, exception)?;
    if let Some(schema) = schema_of(interp, heap, class)? {
        let name = rt_slot(heap, schema, es::TAG_NAME)?;
        if name.is_reference() && is_well_known(interp, heap, name, w::SYMBOL) {
            return Ok(name);
        }
    }
    rt_slot(heap, class, class_object::NAME)
}

/// [`reconstruct`] with the placement, the allocation class and the kind of non-resumable
/// record `rebuild` names (ADR-019 L.4–L.5: the abort boundary's reconstruction outside the
/// attempt with the runtime tag, [`NonResumable::Boundary`]), telling apart what [`reconstruct`]
/// answers as `Descriptive`: a description that is not typed, one whose schema names no class a
/// reconstruction could establish ([`Rebuilt::Unsupported`]) and an allocation failure
/// ([`Rebuilt::Exhausted`]). The description is the caller's to root; a fresh instance of the
/// schema's class by raw allocation — no `new`, no `initialize` (§19.11.8; F-34.3-057) — with
/// the decoded fields and the omission defaults installed by position.
pub fn reconstruct_in(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    description: Oop,
    rebuild: Rebuild,
) -> Result<Rebuilt, VmError> {
    if !is_well_known(interp, heap, description, w::FAILURE_DESCRIPTION)
        || heap.len(description) < fd::SLOT_COUNT
        || heap.tag(description) != Tag::VALUE
    {
        return Ok(Rebuilt::Descriptive);
    }
    let delivery = rt_slot(heap, description, fd::DELIVERY)?;
    let schema = rt_slot(heap, description, fd::SCHEMA)?;
    if !symbol_is(heap, delivery, b"typed") || is_nil(interp, schema) {
        return Ok(Rebuilt::Descriptive);
    }
    let class = rt_slot(heap, schema, es::EXCEPTION_CLASS)?;
    // Slice WS-K34: an exception class the class table records (§19.11.8: the schema's class),
    // never `Boolean`, whose instance `Boolean basicNew` refuses, nor a forged class naming any
    // record — the allocation below is raw and runtime-protected.
    if is_nil(interp, class)
        || !interp.is_recorded_behavior(heap, class)
        || !interp.is_exception_class(heap, class)
    {
        return Ok(Rebuilt::Unsupported);
    }
    let class_index = interp.class_index_of_class(heap, class)?;
    let Some(record) = heap.classes().get(class_index) else {
        return Ok(Rebuilt::Unsupported);
    };
    let request = AllocRequest {
        class: class_index,
        format: record.format,
        branch: record.branch,
        tag: Tag::RUNTIME,
        len: record.instance_size as usize,
        alloc_class: rebuild.alloc_class,
        runtime: false,
        outside_attempt: false,
    };
    let pins = Pins::open(interp);
    let description_h = pins.hold(interp, description);
    let class_h = pins.hold(interp, class);
    // Raw allocation where the placement says: no `new`, no `initialize` (§19.11.8).
    let allocated = rebuild
        .placement
        .request(interp, process, request)
        .and_then(|request| interp.alloc(heap, process, request));
    let description = pins.get(interp, description_h);
    let class = pins.get(interp, class_h);
    pins.release(interp);
    let exception = match allocated {
        Ok(oop) => oop,
        Err(VmError::Allocation(_) | VmError::AllocFault(_)) => return Ok(Rebuilt::Exhausted),
        Err(e) => return Err(e),
    };
    // Nothing allocates below: the oops stay current. C.11: the stores below fill the instance
    // just allocated in the current allocation frame — inside an attempt (`failureReconstruct`
    // there) its chunks; the abort boundary's reconstruction runs after the rollback, outside any
    // attempt, where `Placement::OutsideAttempt` changes nothing — so they stay trusted stores
    // into a fresh object; the reads are of the frozen description and of class metadata.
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
    // Omission defaults by position; the runtime-handled fields stay nil (§19.11.1).
    let schema = rt_slot(heap, description, fd::SCHEMA)?;
    let omissions = rt_slot(heap, schema, es::OMISSIONS)?;
    if !is_nil(interp, omissions) {
        for i in 0..heap.len(omissions) {
            let pair = rt_slot(heap, omissions, i)?;
            let name = rt_slot(heap, pair, 0)?;
            let default = rt_slot(heap, pair, 1)?;
            if runtime_handled(heap, name) {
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
    // What lapsed at this boundary; the exception that crossed it may have had an earlier one, which
    // stays behind (§19.12.11).
    if named > exception_object::LAPSED_OFFER {
        let lapsed = rt_slot(heap, description, fd::LAPSED_OFFER)?;
        rt_set_slot(heap, exception, exception_object::LAPSED_OFFER, lapsed)?;
    }
    // The record is weak and may allocate (a GC point; the caller roots the description, for
    // the delivery a failed record falls back to).
    match interp.mark_non_resumable(heap, process, exception, rebuild.kind) {
        Ok(exception) => Ok(Rebuilt::Typed(exception)),
        Err(VmError::Allocation(_) | VmError::AllocFault(_)) => Ok(Rebuilt::Exhausted),
        Err(e) => Err(e),
    }
}

/// Whether `name` is a field of `Exception` that the runtime alone handles (§19.11.1): no payload,
/// and no omission when a schema lists it.
fn runtime_handled(heap: &Heap, name: Oop) -> bool {
    (exception_object::RUNTIME_HANDLED.iter()).any(|field| symbol_is(heap, name, field.as_bytes()))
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
    let read = || {
        mt_interp::local_grants::resolve_object_of(interp, heap, process, exception, Access::Read)
    };
    match mt_authority::judged_at_once(read) {
        Ok(_) => {}
        // Authority that came back while the attempt ran, which no view of it can take with its
        // reads (§3.4.1; ADR-019 C.2, B.6): the attempt's retry, not the primitive's failure.
        Err(AccessFault::Conflict(conflict)) => {
            return Ok(PrimResult::Control(interp.retry_attempt_for(
                heap,
                process,
                RetryWait::None,
                Some(conflict),
            )));
        }
        Err(_) => return fail(),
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
        // A read of a shared location through the attempt's mode — a field of a region-0 or
        // shared region's exception or cause, a slot a projection reads (WS-X1.2) — could not be
        // made consistent (ADR-019 L.3, C.11, D.3, D.6): inside an attempt it retries (B.6),
        // internal conflict recovery rather than the primitive's failure, for the conflict the
        // read met, which decides a family member's recovery (ADR-020 E.1–E.3). Outside an attempt
        // `Plain` never asks for a retry.
        Encoded::Retry(conflict) if process.attempt.is_some() => Ok(PrimResult::Control(
            interp.retry_attempt_for(heap, process, RetryWait::None, Some(conflict)),
        )),
        // A read that could not join the attempt's read set (ADR-020 F.6; slice WS-X2.1): F.6's
        // path, which no retry recovers — an outer attempt aborts without one, a member hands in
        // an exhaustion.
        Encoded::Exhausted if process.attempt.is_some() => Ok(PrimResult::Control(
            interp.retry_attempt_for(heap, process, RetryWait::None, Some(Conflict::Exhausted)),
        )),
        Encoded::Retry(_) | Encoded::Exhausted => fail(),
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
    // Slice WS-K34: a description the encoder made — it completes every one read-only (tag 1),
    // and no program can give an identity object that tag —, never a `FailureDescription
    // basicNew` whose schema names the class to instantiate.
    if !is_well_known(interp, heap, description, w::FAILURE_DESCRIPTION)
        || heap.tag(description) != Tag::VALUE
    {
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
        // ADR-018 A.1: 24 packed bits; the 48-bit origin travels in the handle's ORIGIN slot.
        let origin = mt_core::Pid::LIMIT - 1;
        let m = minimal_failure(Reason::EncodingExhaustion, origin);
        let word = m.pack();
        assert!(Oop::small_integer(word).is_some());
        assert_eq!(word >> 24, 0, "24 bits");
        let back = MinimalFailure::unpack(word).unwrap();
        assert_eq!(
            back.category(),
            Some(mt_core::ErrorCategory::ResourceFailure)
        );
        assert_eq!(back.reason(), Some(Reason::EncodingExhaustion));
        assert_eq!(back.flags, mt_ledger::flags::DETAIL_OMITTED);
        assert_eq!(back.origin, 0, "not packed");
        assert_eq!(back.with_origin(origin), m);
        assert_eq!(MinimalFailure::unpack(-1), None);
        assert_eq!(MinimalFailure::unpack(1 << 24), None);
        assert_eq!(Reason::from_u8(9), None);
        for reason in [
            Reason::ApplicationExhaustion,
            Reason::AdmissionExhaustion,
            Reason::EncodingExhaustion,
            Reason::ReconstructionExhaustion,
            Reason::ResultAssemblyExhaustion,
            Reason::CleanupFailureNoDetail,
            Reason::VmFault,
            Reason::StepLimit,
            Reason::AllocationLimit,
        ] {
            assert_eq!(Reason::from_u8(reason as u8), Some(reason));
            assert!(!reason.symbol().is_empty());
        }
        assert_eq!(Limits::default().causal_depth, 16);
    }

    #[test]
    fn a_shared_read_the_attempt_cannot_keep_retries() {
        // ADR-019 L.3, D.3 (§19.2; WS-X1.2): a failed extension retries the attempt; a refusal
        // before effect and the grant states, which no slot has, leave the field unreadable; a slot
        // outside its object and a corrupt orec stay a broken layout. ADR-020 F.6 (slice WS-X2.1):
        // a read the read set could not take is a witness exhaustion, which no retry recovers.
        for conflict in [
            Conflict::ReadInvalidated,
            Conflict::ValidationFailed,
            Conflict::CodeChanged,
            Conflict::Doomed,
        ] {
            assert_eq!(
                refused(ModeFault::Conflict(conflict)),
                Refused::Retry(conflict),
                "the conflict travels: it decides a family member's recovery"
            );
        }
        assert_eq!(
            refused(ModeFault::Conflict(Conflict::Exhausted)),
            Refused::Exhausted
        );
        for error in [
            CellError::ReadOnlyGranted,
            CellError::ExclusiveActive,
            CellError::Locked,
        ] {
            assert_eq!(refused(ModeFault::Cell(error)), Refused::Unreadable);
        }
        assert_eq!(
            refused(ModeFault::Access(AccessFault::Suspended)),
            Refused::Unreadable
        );
        for error in [CellError::Bounds, CellError::Corrupt] {
            assert_eq!(refused(ModeFault::Cell(error)), Refused::Layout);
        }
    }
}
