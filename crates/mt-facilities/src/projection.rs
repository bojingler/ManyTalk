//! Export projections in the trusted encoder (ADR-016 §3; ADR-011 F.2 amendment): a failure
//! field declared `#projection` — or `#described`, which encodes exactly as `#projection` while
//! the describers of ADR-016 §4 do not exist — crosses as a fresh `ProjectedDescription` value
//! (`mt_core::layout::projected_description`) produced here with raw slot reads.
//!
//! # Encoding a value in a projected position
//!
//! 1. **As itself** when it is admissible as a value for the recipient — an immediate, `nil`,
//!    `true`, `false`, a reference-free value (ADR-016 §2), or a completed value whose identity
//!    references pass the boundary engine — and fits the limits. Values have no identity, so
//!    nothing aliases.
//! 2. **Described** otherwise, through the projection of its class — its own
//!    (`class_object::EXPORT_PROJECTION`), the nearest superclass's (marked `#inherited`, the
//!    subclass's own fields not read), or a kernel one (the `kernel` slot names the built-in
//!    extraction of a collection or stream) — into a fresh `ProjectedDescription`: the
//!    projection (its identity is the tag), the safe class name (the class record's name
//!    Symbol, never the class), the described field names and their encoded values, the marks.
//! 3. **Marks only**, with the safe class name and no fields, when the object is on the current
//!    path (`#cycle`), its class chain declares no projection (`#noProjection`), the depth or
//!    node bound is reached (`#truncated` with `#depth` or `#nodes`), or the failing execution
//!    may not read it (`#unreadable`, §19.11.5: the encoder reads with the producer's authority).
//!
//! **A value that does not fit** the limits is described like an object, marked `#truncated` with
//! `#nodes` or `#bytes`: field by field where its class has a projection, by marks alone where it
//! has none — a number above all, which is replaced as a whole and never shortened (§1.4, §19.8).
//!
//! A declared field of kind `#projection`/`#described` is encoded by this rule; a field of
//! another kind keeps its schema meaning (`#immutableText` cut to the byte budget and marked
//! `#truncated` `#bytes`, `#completedValue` and `#survivingReference` admitted as such,
//! `#boundedSequence` elements encoded by this rule and cut to the sequence bound), and a value
//! that is not of its declared kind is described by this rule instead — explicitly, never
//! presented as faithful (§19.11.7). No aliasing: a shared identity object is described again at
//! each occurrence and counts against the budget each time. A completed value described field by
//! field — it holds a reference that may not cross, or does not fit — has no identity to alias: it
//! is described once at each depth below one object, and its description counts once there, however
//! many paths reach it (§1.4). A cycle always passes through an identity object, and is cut there.
//!
//! # A description that crosses again (ADR-016's amendment of 2026-12-26)
//!
//! A `ProjectedDescription` is a value and crosses as itself, but for one place: its two Arrays are
//! identity objects, and those that a closed child's boundary has allocated end with the transaction
//! around it (§19.5). There the encoder makes another description of the same object
//! (`Encoder::described_again`): the projection, the class name and the marks as they were, every field
//! encoded again by its kind. It counts and is limited as a first description of the same graph is, one
//! with marks alone as the one node that it was (`Encoder::bare_again`). A program can fill an object of
//! the class by reflection. What the encoder could not have put there makes it an object like any other
//! (`Draft::again`).
//!
//! # Bounds
//!
//! The payload's limits (`Limits::payload_nodes`, `payload_bytes`; the failure module) bound the
//! projections with every other field, `Limits::projection_depth` and `sequence_len` their nesting
//! and their sequences. A projection's declared `#limits` narrow them for the subtree it describes:
//! `#depth` levels from its object, `#nodes` and `#bytes` for what the subtree carries, its own
//! description included, `#sequenceLength` per sequence. Nodes are descriptions, encoded field and
//! element values, and the fields of the values among them; bytes are the elements of the texts,
//! byte sequences, characters and numbers they carry, a number by its bits (§1.4). Each distinct
//! value counts once in the subtree. The recursion is native and bounded by the depth
//! cap (at most 64, the plan's limit range).
//!
//! # Allocation and rooting
//!
//! Every allocation is `AllocationClass::Reporting` and is preceded by the fault hook
//! (`DuringFailureEncoding`, `FailureEncode`); a failure is `Exhausted`, which makes the whole
//! export the minimal failure (§27.6.4). Every oop held across an allocation lives in a
//! [`Pins`] frame of the interpreter and is re-read after it; the current path is a list of
//! pin handles of the enclosing frames.
//!
//! # Transactions: the reads are the attempt's (ADR-019 L.3; WS-X1.1, WS-X1.2)
//!
//! Projection reads are payload extraction: they belong to the failing attempt's view and
//! witness (§19.11.5, §16.7, §20; ADR-016 §3 as amended by ADR-019 L). Every read of a projected
//! object's storage goes through `Encoder::field` and `Encoder::bytes_of` (`occupied` reads a
//! table's slots through `field`), which read a shared location — a slot or 64-bit unit of a
//! region-0 object or of a shared region's object — through the process's access mode: inside an
//! attempt, at its abort boundary before the rollback or in a `FailureDescription of:` it runs, the
//! attempt's view (D.3) — its own tentative writes first, from its redo buffer, every other read
//! joining its read set, an extension past its read version revalidating the rest —, so a
//! description reports what the attempt saw and wrote (§19.2: "Descriptive values may report valid
//! tentative computations") and its reads are validated with the attempt's; outside an attempt
//! `Plain`'s versioned read, the committed value, never a commit in part (§3.4, D.2). A read that
//! cannot be made consistent marks the export a retry and ends its reads: the attempt retries
//! instead of exporting and the next attempt's export describes its own view (§19.2: "internal
//! conflict retries do not export application failure descriptions"). Owner-only storage is read
//! plainly, the tentative values the attempt's mode reads plainly too (C.1).
//!
//! The description is a fresh value, so no discarded identity survives (§19.5): every allocation
//! of a projection at an abort boundary goes where the encoder's go — outside the aborted
//! attempt's chunks, with the runtime tag (`Placement::OutsideAttempt`) —, a value crossing as
//! itself that the attempt allocated is copied out (`Encoder::carry`), and an identity object the
//! attempt allocated — also one read out of a shared slot, possibly out of the attempt's redo
//! buffer — is not admissible as itself, so it is described; a projection never makes a delivery
//! descriptive (ADR-016 §3, "Delivery"). A reference from before the attempt that a
//! `#survivingReference` field of a projection holds is admissible and keeps its identity
//! (§19.4).
//!
//! **ADR-019 C.11** (WS-T1.4's audit; the eleven projection reads it left to WS-A9.4 and WS-X1.2,
//! resolved): the stores of this module fill objects the projection allocated itself under the
//! export's placement (`Placement::fill`): in the current allocation frame — inside an attempt its
//! chunks — for an ordinary export, outside the aborted attempt's chunks at an abort boundary,
//! which makes them bookkeeping (C.6). The reads fall in three kinds:
//!
//! - **shared locations, through the mode** (L.3, D.3, J.3): a declared field's slot
//!   (`declared_fields`), a sequence's or a collection's element (`encoded_elements`), a hashed
//!   table's slots (`occupied`), a kernel layout's named slots (`kernel_fields`' `slot_of`: an
//!   `OrderedCollection`'s `array`, `firstIndex` and `lastIndex`, a `Set`'s and a `Dictionary`'s
//!   `array`, a `StringBuilder`'s `buffer`, `byteCount` and `characterCount`, a stream's
//!   `collection`, `position` and `readLimit`), a dictionary's associations and their `key` and
//!   `value` (`encoded_association`), a builder's buffer and a `ByteBuffer`'s bytes (`bytes_of`)
//!   — each a plain load when the object is owner-only, one shared access when it is a region-0
//!   or shared region's object;
//! - **owner-only storage, plainly**: the same sites over an object no other execution can reach
//!   (C.1), and an object the attempt allocated itself, which the attempt's mode reads plainly
//!   wherever it lives (J.7);
//! - **untracked** (C.9): projection metadata — a class's `EXPORT_PROJECTION` and `SUPERCLASS`, a
//!   projection's `fields`, limits and `kernel`, instance-variable names (`find_projection`,
//!   `declared_limit`, `KernelKind::of`, `named_slot`) —, headers (class, format, length) and
//!   completed values (`carried_bytes`' text, the boundary engine's walk in `admissible`), whose
//!   change is a code modification B.10 compares or that cannot change at all.
//!
//! The authority check of `readable` (`resolve_object`, §19.11.5: "Extraction must respect the
//! source execution's valid access") is no read of a location: authority is not snapshot data
//! (§16.7.2), and an object the producer may not read, or whose access a grant coordinates, is
//! described `#unreadable`. A slot that cannot be read marks the description unreadable.

use std::collections::HashMap;

use mt_authority::tm::Conflict;
use mt_authority::{Access, AccessFault};
use mt_core::layout::{
    association_object, class_object, export_projection as ep, projected_description as pd,
    well_known_classes as w,
};
use mt_core::{AllocationClass, Branch, Format, Oop, Tag};
use mt_heap::{AllocRequest, Heap};
use mt_interp::{Interpreter, VmError};
use mt_process::Process;

use crate::carry::{Excess, attempt};
use crate::failure::{
    Attempt, Encoder, Exhausted, Kind, named_slot_count, reporting, reporting_check, text_prefix,
};
use crate::support::{
    Pins, is_nil, is_well_known, rt_int, rt_slot, slot_index_of, small, sym, symbol_is,
};

/// The bounds of one description subtree beside its nodes and bytes, which the payload counts:
/// the deepest level it may describe, and the length of its sequences.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Caps {
    depth: usize,
    sequence: usize,
}

/// The values an export described field by field (the module's text): `ExportedValues::described`
/// holds them, and `ExportedValues::made` their descriptions.
#[derive(Debug, Default)]
pub(crate) struct Descriptions {
    /// Where a description lies in `made`, by the record of the value, its depth and the context.
    made: HashMap<(usize, usize, u32), usize>,
    /// The innermost object under description that is no value or declares limits: what is
    /// described below it at one depth meets the same limits and the same path.
    context: u32,
    /// How many contexts there were.
    contexts: u32,
    /// Where the descriptions without fields that were made again lie in `made`, each before the new one: by
    /// the record that all equal ones have, the depth and the context.
    bare: HashMap<(usize, usize, u32), Vec<usize>>,
}

/// The built-in extraction of a kernel projection (`ExportProjection >> kernel`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KernelKind {
    Indexed,
    Ordered,
    Set,
    Dictionary,
    Text,
    Bytes,
    Stream,
}

impl KernelKind {
    fn of(heap: &Heap, symbol: Oop) -> Option<KernelKind> {
        let name = (symbol.is_reference() && heap.format(symbol) == Format::Bytes)
            .then(|| heap.bytes(symbol))?;
        Some(match name {
            b"indexed" => KernelKind::Indexed,
            b"ordered" => KernelKind::Ordered,
            b"set" => KernelKind::Set,
            b"dictionary" => KernelKind::Dictionary,
            b"text" => KernelKind::Text,
            b"bytes" => KernelKind::Bytes,
            b"stream" => KernelKind::Stream,
            _ => return None,
        })
    }

    /// The fields that a description through this projection lists, in their order
    /// (`Encoder::kernel_fields`), with what each holds.
    fn listed(self) -> &'static [(&'static str, FieldKind)] {
        const SIZE: (&str, FieldKind) = ("size", FieldKind::Size);
        match self {
            KernelKind::Indexed | KernelKind::Ordered | KernelKind::Set => {
                const {
                    &[
                        SIZE,
                        (
                            "elements",
                            FieldKind::Elements {
                                associations: false,
                            },
                        ),
                    ]
                }
            }
            KernelKind::Dictionary => {
                const {
                    &[
                        SIZE,
                        ("associations", FieldKind::Elements { associations: true }),
                    ]
                }
            }
            KernelKind::Text | KernelKind::Bytes => {
                const { &[SIZE, ("contents", FieldKind::Contents)] }
            }
            KernelKind::Stream => {
                const {
                    &[
                        ("position", FieldKind::Bound),
                        ("readLimit", FieldKind::Bound),
                        ("collection", FieldKind::Object),
                    ]
                }
            }
        }
    }
}

/// What a field of a description holds, for a further description of the same object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FieldKind {
    /// A field that the class's projection declares, with its kind.
    Declared(Kind),
    /// `elements` or `associations` of a collection.
    Elements { associations: bool },
    /// `contents` of a builder or a buffer.
    Contents,
    /// `collection` of a stream.
    Object,
    /// `position` or `readLimit` of a stream: left out where it does not fit.
    Bound,
    /// `size`, which counts nothing.
    Size,
}

/// A field that a description lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Listed {
    name: FieldName,
    kind: FieldKind,
}

/// Where the name of a field comes from: never from the description, which a program may have filled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FieldName {
    /// The first of the projection's pair at this index.
    Declared(usize),
    /// One of the kernel's (`KernelKind::listed`).
    Kernel(&'static str),
}

/// Every mark that a description can have.
const MARKS: i64 = pd::MARK_TRUNCATED
    | pd::MARK_CYCLE
    | pd::MARK_UNREADABLE
    | pd::MARK_NO_PROJECTION
    | pd::MARK_INHERITED;

/// Whether `value` is a completed Symbol spelled `name`. Nobody can tell a program's own from the interned
/// one (§1.1), so both are.
fn is_symbol(interp: &Interpreter, heap: &Heap, value: Oop, name: &[u8]) -> bool {
    is_well_known(interp, heap, value, w::SYMBOL)
        && heap.is_completed(value)
        && symbol_is(heap, value, name)
}

/// The fields that the Array `names` of a description through `projection` lists: some of those that the
/// projection has, in its order and each once, as the encoder lists them. `None` for any other names.
fn listed_fields(
    interp: &Interpreter,
    heap: &Heap,
    projection: Oop,
    names: Oop,
) -> Result<Option<Vec<Listed>>, VmError> {
    let kernel = KernelKind::of(heap, rt_slot(heap, projection, ep::KERNEL)?);
    let declared = rt_slot(heap, projection, ep::FIELDS)?;
    let count = kernel.map_or_else(|| heap.len(declared), |kernel| kernel.listed().len());
    if heap.len(names) > count {
        return Ok(None);
    }
    let mut listed = Vec::with_capacity(heap.len(names));
    let mut next = 0;
    for index in 0..heap.len(names) {
        let name = rt_slot(heap, names, index)?;
        let field = loop {
            if next == count {
                return Ok(None);
            }
            let at = next;
            next += 1;
            if let Some(kernel) = kernel {
                let (known, kind) = kernel.listed()[at];
                if is_symbol(interp, heap, name, known.as_bytes()) {
                    let name = FieldName::Kernel(known);
                    break Listed { name, kind };
                }
                continue;
            }
            let pair = rt_slot(heap, declared, at)?;
            if let Some(kind) = Kind::parse(heap, rt_slot(heap, pair, 1)?)
                && is_symbol(interp, heap, name, heap.bytes(rt_slot(heap, pair, 0)?))
            {
                let name = FieldName::Declared(at);
                break Listed {
                    name,
                    kind: FieldKind::Declared(kind),
                };
            }
        };
        listed.push(field);
    }
    Ok(Some(listed))
}

/// A description under construction: every oop a pin handle of the frame that builds it.
struct Draft {
    projection: Option<usize>,
    class_name: usize,
    /// `(name Symbol, encoded value)` handle pairs.
    fields: Vec<(usize, usize)>,
    marks: i64,
    truncation: Option<&'static str>,
    /// For a description that is made again: why the other was cut. What is cut now, before the place
    /// where that was, comes first.
    earlier: Option<&'static str>,
}

impl Draft {
    /// The draft of `object`'s description, with its safe class name alone.
    fn of(interp: &mut Interpreter, heap: &Heap, pins: &Pins, object: Oop) -> Draft {
        let class_name = safe_class_name(interp, heap, object);
        Draft {
            projection: None,
            class_name: pins.hold(interp, class_name),
            fields: Vec::new(),
            marks: 0,
            truncation: None,
            earlier: None,
        }
    }

    /// The draft of another description like the one behind `object`, if that is one as the encoder makes
    /// them: its class name and marks, and its projection where it has fields. `None` for anything else, a
    /// `ProjectedDescription` that a program has filled with something else included: that says nothing
    /// which the encoder has ever said of an object, and a part of it would pass for the whole (§19.11.6,
    /// §19.11.7). So it is described like any other object.
    ///
    /// Nothing is taken over from it as it stands. The projection is the runtime's, since only that makes
    /// an identity object of the class read-only; the names of the fields are the projection's or the
    /// kernel's ([`listed_fields`]); the marks are a small number and the reason one of four words; the
    /// class name is [`class_name_again`](Encoder::class_name_again)'s, and the fields are encoded.
    fn again(
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        pins: &Pins,
        encoder: &mut Encoder<'_>,
        object: usize,
    ) -> Attempt<Option<Draft>> {
        let held = pins.get(interp, object);
        if !is_well_known(interp, heap, held, w::PROJECTED_DESCRIPTION) || !heap.is_completed(held)
        {
            return Ok(Ok(None));
        }
        let projection = rt_slot(heap, held, pd::PROJECTION)?;
        let marks = rt_slot(heap, held, pd::MARKS)?.small_integer_value();
        let Some(marks) = marks.filter(|marks| marks & !MARKS == 0) else {
            return Ok(Ok(None));
        };
        let reason = rt_slot(heap, held, pd::TRUNCATION)?;
        let earlier = (["depth", "nodes", "bytes", "sequenceLength"].into_iter())
            .find(|name| is_symbol(interp, heap, reason, name.as_bytes()));
        if earlier.is_none() && !is_nil(interp, reason) {
            return Ok(Ok(None));
        }
        let has_projection = is_well_known(interp, heap, projection, w::EXPORT_PROJECTION)
            && heap.tag(projection) == Tag::VALUE;
        let lists_fields = has_projection
            && match described_fields(interp, heap, held)? {
                Some((names, _)) => listed_fields(interp, heap, projection, names)?.is_some(),
                None => false,
            };
        if !lists_fields && !is_bare(interp, heap, held)? {
            return Ok(Ok(None));
        }
        let projection = lists_fields.then(|| pins.hold(interp, projection));
        let class_name = encoder.class_name_again(interp, heap, process, pins, object);
        let Some(class_name) = attempt!(class_name) else {
            return Ok(Ok(None));
        };
        Ok(Ok(Some(Draft {
            projection,
            class_name: pins.hold(interp, class_name),
            fields: Vec::new(),
            marks: match earlier {
                Some(_) => marks & !pd::MARK_TRUNCATED,
                None => marks,
            },
            truncation: None,
            earlier,
        })))
    }

    /// The place where the description that is made again was cut for `reason` has come, if that was why.
    fn reached(&mut self, reason: &'static str) {
        if self.earlier == Some(reason) {
            self.truncate(reason);
        }
    }

    /// Marks the description `#truncated`; the first reason stays.
    fn truncate(&mut self, reason: &'static str) {
        self.marks |= pd::MARK_TRUNCATED;
        self.truncation.get_or_insert(reason);
    }
}

/// Whether `value` is a description without fields, as the encoder makes them (`Encoder::build`). It holds no
/// reference, and so it would cross as a value.
fn is_bare(interp: &Interpreter, heap: &Heap, value: Oop) -> Result<bool, VmError> {
    if !is_well_known(interp, heap, value, w::PROJECTED_DESCRIPTION) || !heap.is_completed(value) {
        return Ok(false);
    }
    for slot in [pd::PROJECTION, pd::FIELD_NAMES, pd::FIELD_VALUES] {
        if !is_nil(interp, rt_slot(heap, value, slot)?) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The Arrays of the field names and the field values of the description `object`, as the encoder makes
/// them: read-only, one name for each value. `None` where a program has put something else there.
fn described_fields(
    interp: &Interpreter,
    heap: &Heap,
    object: Oop,
) -> Result<Option<(Oop, Oop)>, VmError> {
    let (names, values) = (
        rt_slot(heap, object, pd::FIELD_NAMES)?,
        rt_slot(heap, object, pd::FIELD_VALUES)?,
    );
    let read_only = |array: Oop| interp.is_array(heap, array) && heap.tag(array) == Tag::VALUE;
    Ok(
        (read_only(names) && read_only(values) && heap.len(names) == heap.len(values))
            .then_some((names, values)),
    )
}

/// Pins the interned Symbol `name` (the kernel field names and the truncation reasons are
/// literals of the corpus, so interning finds them without allocating).
fn hold_symbol(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    pins: &Pins,
    name: &str,
) -> Result<usize, VmError> {
    let symbol = sym(interp, heap, process, name)?;
    Ok(pins.hold(interp, symbol))
}

/// The slots of a hash table of `slots` slots in the order of the corpus's one walk
/// (`HashedCollection class >> slotsOf:do:`, slice WS-K100): ascending up to 64 slots, else in
/// seven lanes — so that a description lists the elements in the order the collection's own `do:`
/// supplies them (`HashedWalkTest` compares the two), and a table filled from the description
/// does not cluster (the size audit's F25).
fn table_walk(slots: usize) -> impl Iterator<Item = usize> {
    let lanes = if slots <= 64 { 1 } else { 7 };
    (0..lanes).flat_map(move |lane| (lane..slots).step_by(lanes))
}

/// The safe class name of `object`: its class record's name Symbol (`#'Foo class'` for a
/// class object), or `nil`.
fn safe_class_name(interp: &Interpreter, heap: &Heap, object: Oop) -> Oop {
    heap.class_index_of(object)
        .and_then(|index| heap.classes().get(index))
        .map(|record| record.name_symbol)
        .filter(|name| name.is_reference())
        .unwrap_or_else(|| interp.nil())
}

/// The projection that describes instances of `class`: its own, or the nearest superclass's
/// (`true`: inherited); `None` when no class of the chain has one or the class objects predate
/// the slot (runtime layout version 3). ADR-019 C.9: class metadata, read untracked — a change of
/// it is code modification, which an attempt compares (B.10) and which is refused inside one.
fn find_projection(
    interp: &Interpreter,
    heap: &Heap,
    class: Oop,
) -> Result<Option<(Oop, bool)>, VmError> {
    let Some(wanted) = interp.well_known_class(w::EXPORT_PROJECTION) else {
        return Ok(None);
    };
    let mut current = class;
    let mut inherited = false;
    while current.is_reference() && !is_nil(interp, current) {
        if heap.len(current) <= class_object::EXPORT_PROJECTION {
            return Ok(None);
        }
        let projection = rt_slot(heap, current, class_object::EXPORT_PROJECTION)?;
        if projection.is_reference() && heap.class_index_of(projection) == Some(wanted) {
            return Ok(Some((projection, inherited)));
        }
        current = rt_slot(heap, current, class_object::SUPERCLASS)?;
        inherited = true;
    }
    Ok(None)
}

/// A declared limit of `projection` (a positive SmallInteger), or `None`. ADR-019 C.9: the
/// projection is an immutable descriptor, read untracked.
fn declared_limit(heap: &Heap, projection: Oop, slot: usize) -> Result<Option<usize>, VmError> {
    Ok(rt_slot(heap, projection, slot)?
        .small_integer_value()
        .and_then(|v| usize::try_from(v).ok())
        .filter(|&v| v > 0))
}

impl Caps {
    /// The caps of the subtree `projection` describes from its object at `depth`: the
    /// projection's declared limits, capped by `self`.
    fn narrowed(self, heap: &Heap, projection: Oop, depth: usize) -> Result<Caps, VmError> {
        Ok(Caps {
            depth: declared_limit(heap, projection, ep::DEPTH_LIMIT)?
                .map_or(self.depth, |limit| self.depth.min(depth - 1 + limit)),
            sequence: declared_limit(heap, projection, ep::SEQUENCE_LIMIT)?
                .map_or(self.sequence, |limit| self.sequence.min(limit)),
        })
    }
}

/// The 0-based slot of the instance variable `name` of `object`'s class, among its named
/// slots, or `None`.
fn named_slot(
    interp: &Interpreter,
    heap: &Heap,
    object: Oop,
    name: &str,
) -> Result<Option<usize>, VmError> {
    let class = interp.class_of(heap, object)?;
    let Some(symbol) = interp.symbol_named(heap, name) else {
        return Ok(None);
    };
    let named = named_slot_count(heap, class)?;
    Ok(slot_index_of(interp, heap, class, symbol)?.filter(|&slot| slot < named))
}

impl Encoder<'_> {
    /// Encodes the value of a field declared `#projection` or `#described` in an escape schema
    /// (ADR-016 §3): as itself where admissible, else a fresh `ProjectedDescription`, within the
    /// export's caps.
    pub(crate) fn encode_projection_field(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        value: Oop,
    ) -> Attempt<Oop> {
        let caps = Caps {
            depth: self.limits.projection_depth,
            sequence: self.limits.sequence_len,
        };
        let mut path = Vec::new();
        self.project(interp, heap, process, value, caps, 1, &mut path)
    }

    /// The marks-only description of `value`, which `excess` keeps out of the payload.
    pub(crate) fn left_out(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        value: Oop,
        excess: Excess,
    ) -> Attempt<Oop> {
        let pins = Pins::open(interp);
        let mut draft = Draft::of(interp, heap, &pins, value);
        draft.truncate(excess.reason());
        let result = self.build(interp, heap, process, &pins, &draft);
        pins.release(interp);
        result
    }

    /// Whether `value` crosses as itself if it fits: an immediate, `nil`, a boolean, or a completed
    /// value admissible for the recipient (O(1) when reference-free).
    fn crosses_as_value(&self, interp: &Interpreter, heap: &Heap, value: Oop) -> bool {
        !value.is_reference()
            || is_nil(interp, value)
            || value == interp.true_object()
            || value == interp.false_object()
            || self.passes_unseen(heap, value)
            || (heap.branch(value) == Branch::Value
                && heap.is_completed(value)
                && self.admissible(interp, heap, value))
    }

    /// Encodes `value` at `depth` in a projected position (module doc, rules 1–3).
    #[allow(clippy::too_many_arguments)]
    fn project(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        value: Oop,
        caps: Caps,
        depth: usize,
        path: &mut Vec<usize>,
    ) -> Attempt<Oop> {
        if self.remaking && is_bare(interp, heap, value)? {
            return self.bare_again(interp, heap, process, value, caps, depth, path);
        }
        if self.crosses_as_value(interp, heap, value) {
            return self.kept(interp, heap, process, value, caps, depth, path);
        }
        self.described(interp, heap, process, value, None, caps, depth, path)
    }

    /// The description without fields `value`, which lies in one that is made again, made again too. It
    /// counts one node, as when it was made, and as then it does so once where the same one stands for
    /// several occurrences of a value. As a value of its own it would count its six fields.
    #[allow(clippy::too_many_arguments)]
    fn bare_again(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        value: Oop,
        caps: Caps,
        depth: usize,
        path: &mut Vec<usize>,
    ) -> Attempt<Oop> {
        let Ok(Some(added)) = interp.exported_mut().described.add(heap, value) else {
            return Ok(Err(Exhausted));
        };
        let key = (added.root, depth, self.descriptions.context);
        let all = &interp.exported().made;
        let known = self.descriptions.bare.get(&key);
        if let Some(&at) = known.and_then(|known| known.iter().find(|&&at| all[at] == value)) {
            return Ok(Ok(all[at + 1]));
        }
        let pins = Pins::open(interp);
        let source = pins.hold(interp, value);
        let made = self.describe(interp, heap, process, &pins, value, None, caps, depth, path);
        let source = pins.get(interp, source);
        pins.release(interp);
        let made = attempt!(made);
        let all = &mut interp.exported_mut().made;
        self.descriptions
            .bare
            .entry(key)
            .or_default()
            .push(all.len());
        all.extend([source, made]);
        Ok(Ok(made))
    }

    /// `value`, admissible as itself, as a description holds it ([`Encoder::carry`]); a value beyond
    /// the limits is described instead, explicitly (ADR-016 §3).
    #[allow(clippy::too_many_arguments)]
    fn kept(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        value: Oop,
        caps: Caps,
        depth: usize,
        path: &mut Vec<usize>,
    ) -> Attempt<Oop> {
        match attempt!(self.carry(interp, heap, process, value)) {
            Ok(carried) => Ok(Ok(carried)),
            Err(excess) => self.described(
                interp,
                heap,
                process,
                value,
                Some(excess),
                caps,
                depth,
                path,
            ),
        }
    }

    /// The description of `object`, which does not cross as itself, for `excess` or because it may
    /// not: a completed value's is made once in its context at `depth`.
    #[allow(clippy::too_many_arguments)]
    fn described(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        object: Oop,
        excess: Option<Excess>,
        caps: Caps,
        depth: usize,
        path: &mut Vec<usize>,
    ) -> Attempt<Oop> {
        // The set has no limits, so that it refuses a value only for want of working storage.
        let record_of = |interp: &mut Interpreter, heap: &Heap, value: Oop| {
            let added = interp.exported_mut().described.add(heap, value);
            added
                .map(|added| added.map(|added| added.root))
                .map_err(|_| Exhausted)
        };
        let occurrence = attempt!(Ok(record_of(interp, heap, object)))
            .map(|record| (record, depth, self.descriptions.context));
        if let Some(&made) = occurrence.and_then(|key| self.descriptions.made.get(&key)) {
            return Ok(Ok(interp.exported().made[made]));
        }
        let pins = Pins::open(interp);
        let result = self.describe(
            interp, heap, process, &pins, object, excess, caps, depth, path,
        );
        pins.release(interp);
        let description = attempt!(result);
        if let Some(key) = occurrence {
            let all = &mut interp.exported_mut().made;
            self.descriptions.made.insert(key, all.len());
            all.push(description);
        }
        Ok(Ok(description))
    }

    /// Describes `object`, an identity object or a value that does not cross as itself.
    #[allow(clippy::too_many_arguments)]
    fn describe(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        pins: &Pins,
        object: Oop,
        excess: Option<Excess>,
        caps: Caps,
        depth: usize,
        path: &mut Vec<usize>,
    ) -> Attempt<Oop> {
        let room = interp.exported_mut().carried.position();
        let object_h = pins.hold(interp, object);
        let again = Draft::again(interp, heap, process, pins, self, object_h);
        let again = attempt!(again);
        let object = pins.get(interp, object_h);
        let is_description = again.is_some();
        let mut draft = again.unwrap_or_else(|| Draft::of(interp, heap, pins, object));
        if let Some(excess) = excess {
            draft.truncate(excess.reason());
        }
        if is_description {
            return self.described_again(
                interp, heap, process, pins, draft, object_h, room, caps, depth, path,
            );
        }
        // From here on what lies below is the program's.
        let outer = std::mem::replace(&mut self.remaking, false);
        let made = self.describe_object(
            interp, heap, process, pins, draft, object, excess, room, caps, depth, path,
        );
        self.remaking = outer;
        made
    }

    /// The class name of the description behind `source`, for another one like it: always the interned
    /// Symbol. The encoder has put that there itself, and it counted under no limit. A Symbol that no table
    /// has is the program's own and counts like every other text of a program, before it is interned.
    /// `None` for one that does not fit, and for anything but a completed Symbol.
    fn class_name_again(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        pins: &Pins,
        source: usize,
    ) -> Attempt<Option<Oop>> {
        let name = rt_slot(heap, pins.get(interp, source), pd::CLASS_NAME)?;
        if !is_well_known(interp, heap, name, w::SYMBOL) || !heap.is_completed(name) {
            return Ok(Ok(None));
        }
        let known = (std::str::from_utf8(heap.bytes(name)).ok())
            .and_then(|spelled| interp.symbol_named(heap, spelled));
        if known.is_some() {
            return Ok(Ok(known));
        }
        let Ok(name) = attempt!(self.carry(interp, heap, process, name)) else {
            return Ok(Ok(None));
        };
        reporting(interp.interned_symbol(heap, process, name))
    }

    /// The description of `object`, no description itself, whose `draft` the caller has begun.
    #[allow(clippy::too_many_arguments)]
    fn describe_object(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        pins: &Pins,
        mut draft: Draft,
        object: Oop,
        excess: Option<Excess>,
        room: bool,
        caps: Caps,
        depth: usize,
        path: &mut Vec<usize>,
    ) -> Attempt<Oop> {
        // A reference back to an object on the current path: cut, never described again.
        if path.iter().any(|&h| pins.get(interp, h) == object) {
            draft.marks |= pd::MARK_CYCLE;
            return self.build(interp, heap, process, pins, &draft);
        }
        let class = interp.class_of(heap, object)?;
        let Some((projection, inherited)) = find_projection(interp, heap, class)? else {
            if excess.is_none() {
                draft.marks |= pd::MARK_NO_PROJECTION;
            }
            return self.build(interp, heap, process, pins, &draft);
        };
        if depth > caps.depth {
            draft.truncate("depth");
            return self.build(interp, heap, process, pins, &draft);
        }
        if !room {
            draft.truncate("nodes");
            return self.build(interp, heap, process, pins, &draft);
        }
        if !self.readable(interp, heap, process, object) {
            draft.marks |= pd::MARK_UNREADABLE;
            return self.build(interp, heap, process, pins, &draft);
        }
        let (marks, truncation) = (draft.marks, draft.truncation);
        if inherited {
            draft.marks |= pd::MARK_INHERITED;
        }
        // C.9: the projection's kernel kind, an immutable descriptor's slot.
        let kernel = KernelKind::of(heap, rt_slot(heap, projection, ep::KERNEL)?);
        draft.projection = Some(pins.hold(interp, projection));
        let object_h = pins.hold(interp, object);
        let is_value = heap.branch(object) == Branch::Value && heap.is_completed(object);
        if !is_value {
            path.push(object_h);
        }
        let fill =
            |encoder: &mut Self, interp: &mut Interpreter, heap: &mut Heap, caps| match kernel {
                Some(kind) => encoder.kernel_fields(
                    interp, heap, process, pins, &mut draft, object_h, kind, caps, depth, path,
                ),
                None => encoder.declared_fields(
                    interp, heap, process, pins, &mut draft, object_h, caps, depth, path,
                ),
            };
        let filled = self.within(interp, heap, projection, caps, depth, !is_value, fill);
        if !is_value {
            path.pop();
        }
        attempt!(filled);
        // A loan can begin at any allocation while the fields are described. What may no longer be read
        // then is described as if that had been so from the start (§19.11.5): none of the fields, and of
        // the object itself its class name alone, where its own slots were refused and not those of the
        // storage it refers to. What the fields have counted stays counted.
        if draft.marks & pd::MARK_UNREADABLE != 0 {
            draft.fields.clear();
            draft.truncation = truncation;
            draft.marks = marks | pd::MARK_UNREADABLE;
            if matches!(kernel, None | Some(KernelKind::Indexed | KernelKind::Bytes)) {
                draft.projection = None;
            } else if inherited {
                draft.marks |= pd::MARK_INHERITED;
            }
        }
        self.build(interp, heap, process, pins, &draft)
    }

    /// Runs `fill`, which encodes the fields of one description at `depth`, under the limits that
    /// `projection` declares for them, and puts back what was open before, whatever `fill` answers. What
    /// is described below meets other limits or another path if the projection declares any, or if the
    /// object is `on_path`, one that a reference can come back to.
    #[allow(clippy::too_many_arguments)]
    fn within(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        projection: Oop,
        caps: Caps,
        depth: usize,
        on_path: bool,
        fill: impl FnOnce(&mut Self, &mut Interpreter, &mut Heap, Caps) -> Attempt<()>,
    ) -> Attempt<()> {
        let narrowed = caps.narrowed(heap, projection, depth)?;
        let nodes = declared_limit(heap, projection, ep::NODE_LIMIT)?;
        let bytes = declared_limit(heap, projection, ep::BYTE_LIMIT)?;
        let limited = nodes.is_some() || bytes.is_some();
        if limited {
            // The description itself is the first node.
            interp.exported_mut().carried.open(
                nodes.map_or(usize::MAX, |nodes| nodes - 1),
                bytes.unwrap_or(usize::MAX),
            );
        }
        let context = self.descriptions.context;
        if on_path || limited || narrowed != caps {
            self.descriptions.contexts += 1;
            self.descriptions.context = self.descriptions.contexts;
        }
        let filled = fill(self, interp, heap, narrowed);
        self.descriptions.context = context;
        if limited {
            interp.exported_mut().carried.close();
        }
        filled
    }

    /// Another description like the one behind `source`, whose `draft` the caller has begun: a
    /// description is a value, but its two Arrays are identity objects, and those of one that a closed
    /// child's boundary has made end with the transaction around it (§19.5). It is made too where the
    /// whole does not fit. Every field is encoded again as it was the first time, by the kind that the
    /// projection declares: a value is carried, a description below is described again, and a reference
    /// that this recipient may not have is described now (§19.4: "A parent allocation may survive a
    /// child abort but not a later parent abort"). So it is the description that the first boundary would
    /// have made if everything had been allocated in the scope that it ended: in the same order, counted
    /// alike, and within the projection's own limits, which hold for what is described now as well.
    #[allow(clippy::too_many_arguments)]
    fn described_again(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        pins: &Pins,
        mut draft: Draft,
        source: usize,
        room: bool,
        caps: Caps,
        depth: usize,
        path: &mut Vec<usize>,
    ) -> Attempt<Oop> {
        // As in `describe`: an object of a class with a projection is not opened below the last level, nor
        // without room for it, and nothing but that is said of it then.
        let opened = draft.projection.is_some() || draft.marks & pd::MARK_UNREADABLE != 0;
        let within = depth <= caps.depth;
        if opened && !(within && room) {
            draft.projection = None;
            draft.marks &= pd::MARK_TRUNCATED;
            draft.earlier = None;
            draft.truncate(if within { "nodes" } else { "depth" });
        }
        let Some(projection) = draft.projection else {
            if let Some(earlier) = draft.earlier {
                draft.truncate(earlier);
            }
            return self.build(interp, heap, process, pins, &draft);
        };
        let declared = pins.get(interp, projection);
        let fill = |encoder: &mut Self, interp: &mut Interpreter, heap: &mut Heap, caps| {
            encoder.fields_again(
                interp, heap, process, pins, &mut draft, source, projection, caps, depth, path,
            )
        };
        let class = rt_slot(heap, declared, ep::PROJECTED_CLASS)?;
        let on_path = rt_int(heap, class, class_object::KIND)? == class_object::KIND_IDENTITY;
        let outer = std::mem::replace(&mut self.remaking, true);
        let filled = self.within(interp, heap, declared, caps, depth, on_path, fill);
        self.remaking = outer;
        attempt!(filled);
        if let Some(earlier) = draft.earlier {
            draft.truncate(earlier);
        }
        self.build(interp, heap, process, pins, &draft)
    }

    /// The fields of the description behind `source`, which `projection` has described, each encoded
    /// again into `draft`.
    #[allow(clippy::too_many_arguments)]
    fn fields_again(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        pins: &Pins,
        draft: &mut Draft,
        source: usize,
        projection: usize,
        caps: Caps,
        depth: usize,
        path: &mut Vec<usize>,
    ) -> Attempt<()> {
        let fields = |interp: &Interpreter, heap: &Heap| {
            described_fields(interp, heap, pins.get(interp, source))?
                .ok_or(VmError::Layout("the fields of a ProjectedDescription"))
        };
        let names = fields(interp, heap)?.0;
        let listed = listed_fields(interp, heap, pins.get(interp, projection), names)?
            .ok_or(VmError::Layout("the field names of a ProjectedDescription"))?;
        for (i, Listed { name, kind }) in listed.into_iter().enumerate() {
            let name = match name {
                FieldName::Declared(at) => {
                    let declared = rt_slot(heap, pins.get(interp, projection), ep::FIELDS)?;
                    let name = rt_slot(heap, rt_slot(heap, declared, at)?, 0)?;
                    pins.hold(interp, name)
                }
                FieldName::Kernel(name) => hold_symbol(interp, heap, process, pins, name)?,
            };
            let value = rt_slot(heap, fields(interp, heap)?.1, i)?;
            let length = (self.is_sequence(interp, heap, value)).then(|| heap.len(value));
            // The fields of a kernel projection count by what they hold.
            if matches!(kind, FieldKind::Declared(_) | FieldKind::Object)
                && !interp.exported_mut().carried.position()
            {
                draft.truncate("nodes");
                break;
            }
            let encoded = match kind {
                FieldKind::Declared(kind) => self.project_field(
                    interp, heap, process, pins, draft, value, kind, caps, depth, path,
                ),
                FieldKind::Elements { associations } if self.is_sequence(interp, heap, value) => {
                    let list = pins.hold(interp, value);
                    self.elements_again(
                        interp,
                        heap,
                        process,
                        pins,
                        draft,
                        list,
                        associations,
                        caps,
                        depth,
                        path,
                    )
                }
                FieldKind::Contents if self.is_text(interp, heap, value) => {
                    self.carried_bytes(interp, heap, process, draft, value, w::STRING)
                }
                FieldKind::Contents if self.is_bytes(interp, heap, value) => {
                    self.carried_bytes(interp, heap, process, draft, value, w::BYTE_ARRAY)
                }
                FieldKind::Bound if self.crosses_as_value(interp, heap, value) => {
                    match attempt!(self.carry(interp, heap, process, value)) {
                        Ok(carried) => Ok(Ok(carried)),
                        Err(excess) => {
                            draft.truncate(excess.reason());
                            continue;
                        }
                    }
                }
                FieldKind::Size if !value.is_reference() => Ok(Ok(value)),
                // Anything that a program has put in the place of the others.
                _ => self.project(interp, heap, process, value, caps, depth + 1, path),
            };
            let encoded = pins.hold(interp, attempt!(encoded));
            draft.fields.push((name, encoded));
            // Where the other description was cut within a field: a text that leaves less than one character
            // of the bytes, a list as long as one may be.
            match kind {
                FieldKind::Declared(Kind::ImmutableText | Kind::ImmutableBytes)
                    if interp.exported().carried.bytes_left() < 4 =>
                {
                    draft.reached("bytes");
                }
                FieldKind::Declared(Kind::BoundedSequence) if length == Some(caps.sequence) => {
                    draft.reached("sequenceLength");
                }
                _ => {}
            }
        }
        Ok(Ok(()))
    }

    /// The elements of the pinned read-only Array `list`, which a description of a collection holds,
    /// each encoded again; those of a dictionary's are `associations`.
    #[allow(clippy::too_many_arguments)]
    fn elements_again(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        pins: &Pins,
        draft: &mut Draft,
        list: usize,
        associations: bool,
        caps: Caps,
        depth: usize,
        path: &mut Vec<usize>,
    ) -> Attempt<Oop> {
        if !associations {
            let indices: Vec<usize> = (0..heap.len(pins.get(interp, list))).collect();
            return self.encoded_elements(
                interp, heap, process, pins, draft, list, &indices, caps, depth, path,
            );
        }
        let mut encoded = Vec::new();
        for i in 0..heap.len(pins.get(interp, list)) {
            if i >= caps.sequence {
                draft.truncate("sequenceLength");
                break;
            }
            if !interp.exported_mut().carried.position() {
                draft.truncate("nodes");
                break;
            }
            let association = rt_slot(heap, pins.get(interp, list), i)?;
            let value = attempt!(self.encoded_association(
                interp,
                heap,
                process,
                association,
                caps,
                depth,
                path
            ));
            encoded.push(pins.hold(interp, value));
        }
        self.frozen_array(interp, heap, process, pins, &encoded)
    }

    /// The fields a declared projection names, in header order (raw slot reads; no message is
    /// sent to the object, §19.11.5).
    #[allow(clippy::too_many_arguments)]
    fn declared_fields(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        pins: &Pins,
        draft: &mut Draft,
        object_h: usize,
        caps: Caps,
        depth: usize,
        path: &mut Vec<usize>,
    ) -> Attempt<()> {
        let projection_h = draft
            .projection
            .expect("a described object has a projection");
        // C.9: the projection's `fields` and their pairs are an immutable descriptor's.
        let count = heap.len(rt_slot(heap, pins.get(interp, projection_h), ep::FIELDS)?);
        for i in 0..count {
            let fields = rt_slot(heap, pins.get(interp, projection_h), ep::FIELDS)?;
            let pair = rt_slot(heap, fields, i)?;
            let name = rt_slot(heap, pair, 0)?;
            let Some(kind) = Kind::parse(heap, rt_slot(heap, pair, 1)?) else {
                continue;
            };
            if !interp.exported_mut().carried.position() {
                draft.truncate("nodes");
                break;
            }
            let object = pins.get(interp, object_h);
            let class = interp.class_of(heap, object)?;
            let named = named_slot_count(heap, class)?;
            let Some(slot) = slot_index_of(interp, heap, class, name)?.filter(|&s| s < named)
            else {
                continue;
            };
            // C.11, J.3, L.3 (WS-X1.2): a projected object's slot — a plain load of owner-only
            // storage (the mode's own read), one shared access through the mode for a region-0
            // or shared region's object (`Encoder::field`): inside an attempt in its view, its
            // own redo first, else a read-set entry. Unreadable — or a read that cannot be made
            // consistent, which marks the export a retry and ends its reads —, the object is
            // marked so.
            let Some(value) = self.field(interp, heap, process, object, slot)? else {
                draft.marks |= pd::MARK_UNREADABLE;
                break;
            };
            let name_h = pins.hold(interp, name);
            let encoded = attempt!(self.project_field(
                interp, heap, process, pins, draft, value, kind, caps, depth, path
            ));
            let value_h = pins.hold(interp, encoded);
            draft.fields.push((name_h, value_h));
        }
        Ok(Ok(()))
    }

    /// One declared field's value under its kind (module doc).
    #[allow(clippy::too_many_arguments)]
    fn project_field(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        pins: &Pins,
        draft: &mut Draft,
        value: Oop,
        kind: Kind,
        caps: Caps,
        depth: usize,
        path: &mut Vec<usize>,
    ) -> Attempt<Oop> {
        if is_nil(interp, value) {
            return Ok(Ok(value));
        }
        // What stands for a value that is not of its kind, or did not fit, is no value of the kind.
        if self.remaking && is_bare(interp, heap, value)? {
            return self.project(interp, heap, process, value, caps, depth + 1, path);
        }
        match kind {
            Kind::Scalar if self.is_scalar(interp, heap, value) => {
                self.kept(interp, heap, process, value, caps, depth + 1, path)
            }
            Kind::ImmutableText if self.is_text(interp, heap, value) => {
                self.carried_bytes(interp, heap, process, draft, value, w::STRING)
            }
            Kind::ImmutableBytes if self.is_bytes(interp, heap, value) => {
                self.carried_bytes(interp, heap, process, draft, value, w::BYTE_ARRAY)
            }
            Kind::CompletedValue if self.is_completed_value(interp, heap, value) => {
                self.kept(interp, heap, process, value, caps, depth + 1, path)
            }
            Kind::SurvivingReference
                if value.is_reference() && self.admissible(interp, heap, value) =>
            {
                self.kept(interp, heap, process, value, caps, depth + 1, path)
            }
            Kind::Optional if self.is_any(interp, heap, value) => {
                self.kept(interp, heap, process, value, caps, depth + 1, path)
            }
            Kind::BoundedSequence if self.is_sequence(interp, heap, value) => {
                let holder = pins.hold(interp, value);
                let len = interp.logical_len(heap, value);
                let indices: Vec<usize> = (0..len).collect();
                self.encoded_elements(
                    interp, heap, process, pins, draft, holder, &indices, caps, depth, path,
                )
            }
            // `#projection`, `#described`, and a value that is not of its declared kind.
            _ => self.project(interp, heap, process, value, caps, depth + 1, path),
        }
    }

    /// A completed text or byte value carried by a description: itself when it fits the bytes left,
    /// else a fresh prefix (cut on a character boundary for text) and `#truncated` `#bytes`.
    fn carried_bytes(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        draft: &mut Draft,
        value: Oop,
        position: usize,
    ) -> Attempt<Oop> {
        if let Ok(carried) = attempt!(self.carry(interp, heap, process, value)) {
            return Ok(Ok(carried));
        }
        // C.9: a completed text or byte value, immutable, read untracked.
        let content = heap.bytes(value).to_vec();
        self.prefix(interp, heap, process, draft, &content, position)
    }

    /// The longest prefix of `content` that fits the bytes left, as a fresh completed value of the
    /// well-known class `position`, with `#truncated` `#bytes`.
    fn prefix(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        draft: &mut Draft,
        content: &[u8],
        position: usize,
    ) -> Attempt<Oop> {
        let left = interp.exported().carried.bytes_left();
        let prefix = if position == w::STRING {
            text_prefix(content, left)
        } else {
            &content[..left.min(content.len())]
        };
        draft.truncate("bytes");
        let prefix = attempt!(self.fresh_byte_value(interp, heap, process, position, prefix));
        Ok(Ok(
            attempt!(self.carry(interp, heap, process, prefix)).unwrap_or(prefix)
        ))
    }

    /// `content` as a completed value of the well-known class `position`: one the description holds
    /// already, a fresh one where it fits, or its [`prefix`](Self::prefix).
    fn contents(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        draft: &mut Draft,
        content: &[u8],
        position: usize,
    ) -> Attempt<Oop> {
        let carried = &interp.exported().carried;
        let whole = if content.len() <= carried.bytes_left() {
            Some(attempt!(
                self.fresh_byte_value(interp, heap, process, position, content)
            ))
        } else {
            interp
                .well_known_class(position)
                .and_then(|class| carried.with_bytes(heap, class, content))
        };
        if let Some(whole) = whole
            && let Ok(carried) = attempt!(self.carry(interp, heap, process, whole))
        {
            return Ok(Ok(carried));
        }
        self.prefix(interp, heap, process, draft, content, position)
    }

    /// The elements `indices` of the pinned `holder`, each encoded at `depth + 1`, as a fresh
    /// read-only Array: at most the sequence bound (`#truncated` `#sequenceLength` beyond it),
    /// each counting a node (`#truncated` `#nodes` when the budget ends first).
    #[allow(clippy::too_many_arguments)]
    fn encoded_elements(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        pins: &Pins,
        draft: &mut Draft,
        holder: usize,
        indices: &[usize],
        caps: Caps,
        depth: usize,
        path: &mut Vec<usize>,
    ) -> Attempt<Oop> {
        let mut encoded: Vec<usize> = Vec::new();
        for (count, &index) in indices.iter().enumerate() {
            if count >= caps.sequence {
                draft.truncate("sequenceLength");
                break;
            }
            if !interp.exported_mut().carried.position() {
                draft.truncate("nodes");
                break;
            }
            // C.11, J.3, L.3 (WS-X1.2): a read-only sequence's element (untracked, C.9), or an
            // element of a projected collection's storage — through the mode, in the attempt's
            // view inside one, when it is a region-0 or shared region's object (`Encoder::field`);
            // unreadable, or marking the export a retry, the description is marked so.
            let Some(element) =
                self.field(interp, heap, process, pins.get(interp, holder), index)?
            else {
                draft.marks |= pd::MARK_UNREADABLE;
                break;
            };
            let value =
                attempt!(self.project(interp, heap, process, element, caps, depth + 1, path));
            encoded.push(pins.hold(interp, value));
        }
        self.frozen_array(interp, heap, process, pins, &encoded)
    }

    /// Whether the failing execution may read `object`, one that it describes, a cause, or the list
    /// of a failure's children (§19.11.5): the producer's authority. No
    /// read of a location, so nothing joins an attempt's read set here: authority is not snapshot
    /// data (§16.7.2), and an object a grant coordinates or suspends for the producer reads as
    /// unreadable rather than waiting (ADR-019 F.3, I.1). Authority that came back during the
    /// attempt and that no consistent view of it can take (§3.4.1; ADR-019 C.2) marks the export a
    /// retry, as a read that cannot be made consistent does, never an unreadable object; an export
    /// that met a conflict before asks for nothing more.
    ///
    /// A candidate that meets the grant of an earlier position may not learn of it (ADR-020 J.3), and
    /// an export cannot wait. The candidate gives its speculation up, as for an exhausted witness
    /// (F.6): it waits for its turn, and describes the failure when it has run again as the head.
    pub(crate) fn readable(
        &mut self,
        interp: &Interpreter,
        heap: &Heap,
        process: &mut Process,
        object: Oop,
    ) -> bool {
        if self.conflict.is_some() {
            return false;
        }
        match mt_interp::local_grants::resolve_object_of(
            interp,
            heap,
            process,
            object,
            Access::Read,
        ) {
            Ok(_) => true,
            Err(AccessFault::Conflict(conflict)) => {
                self.conflicted(conflict);
                false
            }
            Err(AccessFault::Turn) => {
                if let Some(attempt) = process.attempt.as_deref_mut() {
                    attempt.witness.give_up();
                }
                self.conflicted(Conflict::Exhausted);
                false
            }
            Err(_) => false,
        }
    }

    /// Whether `object`, which was [`readable`](Self::readable), still is after the allocations since: the
    /// question again for an object of a shared region, and nothing for any other, which nobody but the
    /// process itself could have lent (`mt_interp::local_grants::resolve_again`).
    pub(crate) fn still_readable(
        &mut self,
        interp: &Interpreter,
        heap: &Heap,
        process: &mut Process,
        object: Oop,
    ) -> bool {
        if mt_authority::shares(&interp.authority, heap, object) {
            return self.readable(interp, heap, process, object);
        }
        // Asked in builds with debug assertions, where only a missing first question is refused.
        if cfg!(debug_assertions) && !self.readable(interp, heap, process, object) {
            assert!(
                self.conflict.is_some(),
                "a failure's description reads an object that it has not asked for (Encoder::readable)"
            );
            return false;
        }
        true
    }

    /// The indices of the slots of `array` — a hashed collection's table — that hold anything but
    /// nil, in the order the collection's own `do:` supplies them (`table_walk`), each slot read as
    /// [`Encoder::field`] reads it (ADR-019 C.11, J.3, L.3: through the mode for a region-0 or
    /// shared region's table, in the attempt's view inside one, so the occupancy the description
    /// lists is the attempt's); `None` when one cannot be read.
    fn occupied(
        &mut self,
        interp: &Interpreter,
        heap: &Heap,
        process: &mut Process,
        array: Oop,
    ) -> Result<Option<Vec<usize>>, VmError> {
        let mut indices = Vec::new();
        for i in table_walk(interp.logical_len(heap, array)) {
            match self.field(interp, heap, process, array, i)? {
                Some(slot) if !is_nil(interp, slot) => indices.push(i),
                Some(_) => {}
                None => return Ok(None),
            }
        }
        Ok(Some(indices))
    }

    /// A fresh read-only Array (Reporting, the export's placement) of the pinned values `items`.
    fn frozen_array(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        pins: &Pins,
        items: &[usize],
    ) -> Attempt<Oop> {
        let array = attempt!(self.array(interp, heap, process, items.len()));
        // The array is this export's (C.11: `Placement::fill`; bookkeeping at an abort boundary).
        for (k, &h) in items.iter().enumerate() {
            self.placement().fill(heap, array, k, pins.get(interp, h))?;
        }
        heap.set_tag(array, Tag::VALUE);
        Ok(Ok(array))
    }

    /// The built-in extraction of a kernel projection (`mt_boot::KERNEL_PROJECTIONS`): the
    /// logical elements of a collection with `#size`, a dictionary's associations, a builder's
    /// `#contents`, a stream's `#collection`, `#position` and `#readLimit`. Layouts are found by
    /// instance-variable name; a layout the encoder does not recognise lists no fields. The `array`
    /// of a collection is an `Array` or an array literal: with anything else there, which only
    /// reflection can put, the layout is not recognised.
    #[allow(clippy::too_many_arguments)]
    fn kernel_fields(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        pins: &Pins,
        draft: &mut Draft,
        object_h: usize,
        kind: KernelKind,
        caps: Caps,
        depth: usize,
        path: &mut Vec<usize>,
    ) -> Attempt<()> {
        let object = pins.get(interp, object_h);
        // C.11, J.3, L.3 (WS-X1.2): the kernel layouts are read slot by slot from the projected
        // object and the storage it holds (its `array`, a builder's `buffer`, a byte object's
        // bytes), which `readable` admitted — plain loads of owner-only storage, the mode's own
        // plain read, and through the mode for a region-0 or shared region's object
        // (`Encoder::field`, `Encoder::bytes_of`), each slot or unit one shared access, in the
        // attempt's view inside one: the size, the bounds and the elements described are then of
        // one state, the attempt's. A slot that cannot be read (a conflict
        // inside an attempt, which marks the export a retry; a refused access) reads
        // as absent.
        let slot_of = |encoder: &mut Self,
                       interp: &Interpreter,
                       heap: &Heap,
                       process: &mut Process,
                       name: &str|
         -> Result<Option<Oop>, VmError> {
            match named_slot(interp, heap, object, name)? {
                Some(slot) => encoder.field(interp, heap, process, object, slot),
                None => Ok(None),
            }
        };
        match kind {
            KernelKind::Indexed | KernelKind::Ordered | KernelKind::Set => {
                // The element source: the holder whose slots hold the elements, and which.
                let (holder, indices, size) = match kind {
                    KernelKind::Indexed => {
                        let class = interp.class_of(heap, object)?;
                        let named = named_slot_count(heap, class)?;
                        let len = interp.logical_len(heap, object);
                        let indices: Vec<usize> = (named..len.max(named)).collect();
                        let size = indices.len();
                        (object, indices, size)
                    }
                    KernelKind::Ordered => {
                        let array = slot_of(self, interp, heap, process, "array")?;
                        let first = slot_of(self, interp, heap, process, "firstIndex")?
                            .and_then(Oop::small_integer_value);
                        let last = slot_of(self, interp, heap, process, "lastIndex")?
                            .and_then(Oop::small_integer_value);
                        let (Some(array), Some(first), Some(last)) = (array, first, last) else {
                            return Ok(Ok(()));
                        };
                        if !interp.is_array(heap, array) {
                            return Ok(Ok(()));
                        }
                        if !self.readable(interp, heap, process, array) {
                            draft.marks |= pd::MARK_UNREADABLE;
                            return Ok(Ok(()));
                        }
                        let len = interp.logical_len(heap, array) as i64;
                        let from = (first - 1).clamp(0, len) as usize;
                        let to = last.clamp(0, len) as usize;
                        let indices: Vec<usize> = (from..to.max(from)).collect();
                        let size = indices.len();
                        (array, indices, size)
                    }
                    _ => {
                        let array = slot_of(self, interp, heap, process, "array")?;
                        let Some(array) = array.filter(|a| interp.is_array(heap, *a)) else {
                            return Ok(Ok(()));
                        };
                        if !self.readable(interp, heap, process, array) {
                            draft.marks |= pd::MARK_UNREADABLE;
                            return Ok(Ok(()));
                        }
                        let Some(indices) = self.occupied(interp, heap, process, array)? else {
                            draft.marks |= pd::MARK_UNREADABLE;
                            return Ok(Ok(()));
                        };
                        let size = indices.len();
                        (array, indices, size)
                    }
                };
                let holder_h = pins.hold(interp, holder);
                let size_name = hold_symbol(interp, heap, process, pins, "size")?;
                let size_value = pins.hold(interp, small(size as i64));
                draft.fields.push((size_name, size_value));
                let elements = attempt!(self.encoded_elements(
                    interp, heap, process, pins, draft, holder_h, &indices, caps, depth, path
                ));
                let elements_h = pins.hold(interp, elements);
                let name = hold_symbol(interp, heap, process, pins, "elements")?;
                draft.fields.push((name, elements_h));
                Ok(Ok(()))
            }
            KernelKind::Dictionary => {
                let array = slot_of(self, interp, heap, process, "array")?;
                let Some(array) = array.filter(|a| interp.is_array(heap, *a)) else {
                    return Ok(Ok(()));
                };
                if !self.readable(interp, heap, process, array) {
                    draft.marks |= pd::MARK_UNREADABLE;
                    return Ok(Ok(()));
                }
                let Some(indices) = self.occupied(interp, heap, process, array)? else {
                    draft.marks |= pd::MARK_UNREADABLE;
                    return Ok(Ok(()));
                };
                let array_h = pins.hold(interp, array);
                let size_name = hold_symbol(interp, heap, process, pins, "size")?;
                let size_value = pins.hold(interp, small(indices.len() as i64));
                draft.fields.push((size_name, size_value));
                let mut encoded: Vec<usize> = Vec::new();
                for (count, &index) in indices.iter().enumerate() {
                    if count >= caps.sequence {
                        draft.truncate("sequenceLength");
                        break;
                    }
                    if !interp.exported_mut().carried.position() {
                        draft.truncate("nodes");
                        break;
                    }
                    // C.11, J.3, L.3: an entry of the table, read as `occupied` read it.
                    let Some(association) =
                        self.field(interp, heap, process, pins.get(interp, array_h), index)?
                    else {
                        draft.marks |= pd::MARK_UNREADABLE;
                        break;
                    };
                    let value = attempt!(self.encoded_association(
                        interp,
                        heap,
                        process,
                        association,
                        caps,
                        depth,
                        path
                    ));
                    encoded.push(pins.hold(interp, value));
                }
                let associations =
                    attempt!(self.frozen_array(interp, heap, process, pins, &encoded));
                let associations_h = pins.hold(interp, associations);
                let name = hold_symbol(interp, heap, process, pins, "associations")?;
                draft.fields.push((name, associations_h));
                Ok(Ok(()))
            }
            KernelKind::Text | KernelKind::Bytes => {
                // The bytes and the logical size: a StringBuilder's UTF-8 buffer up to
                // `byteCount` (size: `characterCount`), a ByteBuffer's bytes.
                let (bytes, size, position) = if kind == KernelKind::Text {
                    let buffer = slot_of(self, interp, heap, process, "buffer")?;
                    let count = slot_of(self, interp, heap, process, "byteCount")?
                        .and_then(Oop::small_integer_value);
                    let characters = slot_of(self, interp, heap, process, "characterCount")?
                        .and_then(Oop::small_integer_value);
                    let (Some(buffer), Some(count), Some(characters)) = (buffer, count, characters)
                    else {
                        return Ok(Ok(()));
                    };
                    if !buffer.is_reference() || heap.format(buffer) != Format::Bytes {
                        return Ok(Ok(()));
                    }
                    if !self.readable(interp, heap, process, buffer) {
                        draft.marks |= pd::MARK_UNREADABLE;
                        return Ok(Ok(()));
                    }
                    let Some(all) = self.bytes_of(interp, heap, process, buffer)? else {
                        draft.marks |= pd::MARK_UNREADABLE;
                        return Ok(Ok(()));
                    };
                    let count = (count.max(0) as usize).min(all.len());
                    // The bytes of a builder are UTF-8. Any others are no text, and the layout is none
                    // that the encoder recognises (§19.11.6).
                    if std::str::from_utf8(&all[..count]).is_err() {
                        return Ok(Ok(()));
                    }
                    (all[..count].to_vec(), characters, w::STRING)
                } else {
                    if heap.format(object) != Format::Bytes {
                        return Ok(Ok(()));
                    }
                    let Some(all) = self.bytes_of(interp, heap, process, object)? else {
                        draft.marks |= pd::MARK_UNREADABLE;
                        return Ok(Ok(()));
                    };
                    let len = interp.logical_len(heap, object).min(all.len());
                    (all[..len].to_vec(), len as i64, w::BYTE_ARRAY)
                };
                let size_name = hold_symbol(interp, heap, process, pins, "size")?;
                let size_value = pins.hold(interp, small(size));
                draft.fields.push((size_name, size_value));
                let contents =
                    attempt!(self.contents(interp, heap, process, draft, &bytes, position));
                let contents_h = pins.hold(interp, contents);
                let name = hold_symbol(interp, heap, process, pins, "contents")?;
                draft.fields.push((name, contents_h));
                Ok(Ok(()))
            }
            KernelKind::Stream => {
                let collection = slot_of(self, interp, heap, process, "collection")?;
                let position = slot_of(self, interp, heap, process, "position")?;
                let read_limit = slot_of(self, interp, heap, process, "readLimit")?;
                let (Some(collection), Some(position), Some(read_limit)) =
                    (collection, position, read_limit)
                else {
                    return Ok(Ok(()));
                };
                let collection_h = pins.hold(interp, collection);
                let position_h = pins.hold(interp, position);
                let read_limit_h = pins.hold(interp, read_limit);
                // The position and the read limit are SmallIntegers (or nil): values, copied out
                // of an aborted attempt's chunks at an abort boundary (ADR-019 L.3).
                for (name, value_h) in [("position", position_h), ("readLimit", read_limit_h)] {
                    let value = pins.get(interp, value_h);
                    if !self.crosses_as_value(interp, heap, value) {
                        continue;
                    }
                    let value_h = match attempt!(self.carry(interp, heap, process, value)) {
                        Ok(value) => pins.hold(interp, value),
                        Err(excess) => {
                            draft.truncate(excess.reason());
                            continue;
                        }
                    };
                    let name = hold_symbol(interp, heap, process, pins, name)?;
                    draft.fields.push((name, value_h));
                }
                if !interp.exported_mut().carried.position() {
                    draft.truncate("nodes");
                    return Ok(Ok(()));
                }
                let collection = pins.get(interp, collection_h);
                let encoded = attempt!(self.project(
                    interp,
                    heap,
                    process,
                    collection,
                    caps,
                    depth + 1,
                    path
                ));
                let encoded_h = pins.hold(interp, encoded);
                let name = hold_symbol(interp, heap, process, pins, "collection")?;
                draft.fields.push((name, encoded_h));
                Ok(Ok(()))
            }
        }
    }

    /// The description of the pinned `object`, which the execution may not read: its class name and the mark,
    /// or the end of the node budget.
    fn unreadable(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        pins: &Pins,
        object: usize,
    ) -> Attempt<Oop> {
        let room = interp.exported_mut().carried.position();
        let mut draft = Draft::of(interp, heap, pins, pins.get(interp, object));
        if room {
            draft.marks |= pd::MARK_UNREADABLE;
        } else {
            draft.truncate("nodes");
        }
        self.build(interp, heap, process, pins, &draft)
    }

    /// One association of a dictionary: itself when it crosses as a value, else a fresh
    /// `Association` (a value, Reporting) of the encoded key and value.
    #[allow(clippy::too_many_arguments)]
    fn encoded_association(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        association: Oop,
        caps: Caps,
        depth: usize,
        path: &mut Vec<usize>,
    ) -> Attempt<Oop> {
        let Some(class) = interp.global_class(heap, "Association") else {
            return self.project(interp, heap, process, association, caps, depth + 1, path);
        };
        let rebuilt = self.remaking
            && heap.class_index_of(association) == Some(class)
            && (is_bare(
                interp,
                heap,
                heap.slot(association, association_object::KEY),
            )? || is_bare(
                interp,
                heap,
                heap.slot(association, association_object::VALUE),
            )?);
        if !rebuilt && self.crosses_as_value(interp, heap, association)
            || heap.class_index_of(association) != Some(class)
            || heap.len(association) < association_object::SLOT_COUNT
        {
            return self.project(interp, heap, process, association, caps, depth + 1, path);
        }
        let pins = Pins::open(interp);
        let result = (|| -> Attempt<Oop> {
            let association_h = pins.hold(interp, association);
            // An identity Association has a domain and loans of its own, whatever holds it (§4.4, §19.11.5):
            // one that the execution may not read, or no longer when its key has been described, is
            // unreadable like any other object.
            if !self.readable(interp, heap, process, association) {
                return self.unreadable(interp, heap, process, &pins, association_h);
            }
            // C.11, J.3, L.3 (WS-X1.2): an identity Association of the projected dictionary, read
            // as the kernel layouts are — through the mode, in the attempt's view inside one, when
            // it is a region-0 or shared region's object (`Encoder::field`); one that marked the
            // export a retry ends its reads.
            let key = association_object::KEY;
            let Some(key) = self.field(interp, heap, process, association, key)? else {
                return self.unreadable(interp, heap, process, &pins, association_h);
            };
            let key = attempt!(self.project(interp, heap, process, key, caps, depth + 1, path));
            let key_h = pins.hold(interp, key);
            let association = pins.get(interp, association_h);
            let value = association_object::VALUE;
            let Some(value) = self.field(interp, heap, process, association, value)? else {
                return self.unreadable(interp, heap, process, &pins, association_h);
            };
            let value = attempt!(self.project(interp, heap, process, value, caps, depth + 1, path));
            let value_h = pins.hold(interp, value);
            if let Err(e) = reporting_check() {
                return Ok(Err(e));
            }
            let request = attempt!(reporting(
                self.placement().request(
                    interp,
                    process,
                    AllocRequest::pointers(class, association_object::SLOT_COUNT)
                        .in_branch(Branch::Value)
                        .in_class(AllocationClass::Reporting),
                )
            ));
            let fresh = attempt!(reporting(interp.alloc(heap, process, request)));
            // The fresh Association is this export's (C.11: `Placement::fill`).
            let placement = self.placement();
            placement.fill(
                heap,
                fresh,
                association_object::KEY,
                pins.get(interp, key_h),
            )?;
            placement.fill(
                heap,
                fresh,
                association_object::VALUE,
                pins.get(interp, value_h),
            )?;
            interp
                .complete_value(heap, fresh)
                .map_err(|_| VmError::Layout("completion of an encoded Association"))?;
            Ok(Ok(fresh))
        })();
        pins.release(interp);
        result
    }

    /// Allocates, fills and completes the `ProjectedDescription` of `draft` (Reporting): the
    /// two field Arrays read-only, `nil` for a description that lists no fields.
    fn build(
        &mut self,
        interp: &mut Interpreter,
        heap: &mut Heap,
        process: &mut Process,
        pins: &Pins,
        draft: &Draft,
    ) -> Attempt<Oop> {
        let Some(class) = interp.well_known_class(w::PROJECTED_DESCRIPTION) else {
            return Err(VmError::MissingClass("ProjectedDescription"));
        };
        let (names_h, values_h) = if draft.projection.is_some() {
            let names: Vec<usize> = draft.fields.iter().map(|&(n, _)| n).collect();
            let values: Vec<usize> = draft.fields.iter().map(|&(_, v)| v).collect();
            let names = attempt!(self.frozen_array(interp, heap, process, pins, &names));
            let names_h = pins.hold(interp, names);
            let values = attempt!(self.frozen_array(interp, heap, process, pins, &values));
            (Some(names_h), Some(pins.hold(interp, values)))
        } else {
            (None, None)
        };
        let truncation_h = match draft.truncation {
            Some(reason) => Some(hold_symbol(interp, heap, process, pins, reason)?),
            None => None,
        };
        if let Err(e) = reporting_check() {
            return Ok(Err(e));
        }
        let request = attempt!(reporting(
            self.placement().request(
                interp,
                process,
                AllocRequest::pointers(class, pd::SLOT_COUNT)
                    .in_branch(Branch::Value)
                    .in_class(AllocationClass::Reporting),
            )
        ));
        let description = attempt!(reporting(interp.alloc(heap, process, request)));
        let nil = interp.nil();
        let get = |h: Option<usize>| h.map_or(nil, |h| pins.get(interp, h));
        // The description is this export's (C.11: `Placement::fill`).
        let placement = self.placement();
        let fill = |heap: &mut Heap, slot: usize, value: Oop| {
            placement.fill(heap, description, slot, value)
        };
        fill(heap, pd::PROJECTION, get(draft.projection))?;
        fill(heap, pd::CLASS_NAME, pins.get(interp, draft.class_name))?;
        fill(heap, pd::FIELD_NAMES, get(names_h))?;
        fill(heap, pd::FIELD_VALUES, get(values_h))?;
        fill(heap, pd::MARKS, small(draft.marks))?;
        fill(heap, pd::TRUNCATION, get(truncation_h))?;
        interp
            .complete_value(heap, description)
            .map_err(|_| VmError::Layout("completion of a ProjectedDescription"))?;
        Ok(Ok(description))
    }
}
