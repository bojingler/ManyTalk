//! Boundary validation (§7; ADR-011 D.2): whether a reference may cross a semantic boundary —
//! into an independent child, into shared storage or a globally accessible slot, into a future
//! result that every observer may read, or along with a transfer unit.
//!
//! The engine is an explicit-stack depth-first walk over the object graph reachable from the
//! validated root, bounded by [`MAX_DEPTH`] and [`MAX_NODES`] so that a hostile or merely deep
//! value fails with [`Violation::TooDeep`] instead of exhausting the native stack. The rules,
//! in the order they are applied to a reference (immediates always pass):
//!
//! 0. **A reference-free completed value** (FORMAT bit 14, written by completion: ADR-016 §2,
//!    the ADR-001 amendment) holds no identity reference at any depth, so it passes at once for
//!    every recipient and mode — as the root, in O(1) whatever its size and depth, and as a part,
//!    without being visited, pushed or counted. The bounds therefore apply only to values that
//!    embed identity references.
//! 1. **Class rules that hold whatever the tag says** ([`BoundaryKinds`], the table of ADR-011
//!    C.5): a protocol object (`Future`, `CancellationCapability`, `Process`,
//!    `TransferReceiver`, `SharedReference`, `SafeCallable`, compiled code, descriptors,
//!    manifests, metaclasses) passes and **stops the walk** — a protocol object is a boundary
//!    of its own (§7.2) and the engine never looks behind it, so it never needs another
//!    process's authority; an owner-bound object (`Task`, `SharedStorageControl`,
//!    `RegionControl`, `OwnedRegion`) fails with [`Violation::OwnerBound`]; an ordinary
//!    `BlockClosure` fails with [`Violation::OrdinaryClosure`] (F-34.3-143), a `Context` with
//!    [`Violation::Context`]; a `TransferResult` fails with
//!    [`Violation::TransferDescriptorOutsidePublication`] unless the mode is [`Mode::Transfer`]
//!    (§7.5).
//! 2. **`Tag::VALUE`** (completed values and read-only identity objects such as literal arrays):
//!    the object passes and every pointer field is pushed — a value may embed restricted identity
//!    references (§1.6, §6.8.4), which are judged by their own rules.
//! 3. **`Tag::RUNTIME`**: a class object (an instance of a metaclass) passes and stops the walk;
//!    any other runtime-protected object of a class the table does not list fails with
//!    [`Violation::Runtime`] — it is reached only through primitives and grants another process
//!    nothing.
//! 4. **`IMAGE_SHARED_TAG`** (region 0, the shared domain): passes and stops — globals and their
//!    instances are shared managed storage (§4.9) whose own slots are validated when they are
//!    written (ADR-011 E.3).
//! 5. **Any other tag**: the owning region's domain decides. `Process(_)` fails with
//!    [`Violation::ProcessOwned`] unless the mode is [`Mode::Transfer`] and the region is the
//!    unit being published — an internal reference moves with the unit (§7.5) and the walk
//!    **descends** into it, so every outgoing reference of the unit reachable from the root is
//!    validated at publication (§4.17.2, §4.18.3); `Actor(_)` fails
//!    with [`Violation::ActorOwned`] (F-34.3-146); `Escrow` and `Discarded` fail; `Shared`
//!    passes. [`Recipient::Assessment`] answers [`Violation::Indeterminate`] for a reference
//!    owned by another process and, in transfer mode, for the assessing process's own objects,
//!    because deciding would need authority or the publication itself (Companion §5: the
//!    assessment is never authority).
//!
//! A process-owned reference is rejected even when the recipient process owns it: a future
//! result must be admissible for *repeated* sharing (§9.4) and a child cannot own anything
//! before it exists. The engine allocates nothing on the heap, so the oops it holds stay valid
//! for the whole walk.

use std::collections::HashSet;

use mt_core::layout::{IMAGE_SHARED_TAG, well_known_classes as w};
use mt_core::{ActorId, ClassIndex, Oop, Pid, Tag};
use mt_heap::Heap;

use crate::tables::{AuthorityTables, Domain, RegionId};

/// The deepest nesting of value representations the walk follows before answering
/// [`Violation::TooDeep`].
pub const MAX_DEPTH: u32 = 64;

/// The most references one validation visits before answering [`Violation::TooDeep`].
pub const MAX_NODES: usize = 1 << 16;

/// Who receives the validated reference (ADR-011 D.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Recipient {
    /// An independent child being created (`childCreate`): the captured bindings.
    Child(Pid),
    /// The arguments of a message to an actor (`actorSend`, `actorSpawn`; ADR-017 B.2 step 2):
    /// the verdicts of [`Recipient::Child`] — deeply shareable values, actor references and the
    /// protocol objects pass; process-owned and actor-owned identity objects (even the
    /// receiving actor's own, ADR-017 open question 2), ordinary blocks, contexts and
    /// owner-bound handles fail (§15.1, §34.1).
    Actor(ActorId),
    /// A shared-storage cell or a globally accessible slot (region 0).
    Shared,
    /// A future result: every observer may read it (§9.4).
    Repeated,
    /// Escrow publication of a transfer unit to one recipient domain (§4.17.2, §4.18.3).
    Transfer {
        /// The sealed region being published; references into it move with the unit.
        unit: RegionId,
        /// The receiving domain.
        recipient: Domain,
    },
    /// A preliminary shareability assessment by the process `by` (`boundaryAssess`, Companion
    /// §5): no grant, no reservation, and [`Violation::Indeterminate`] wherever a verdict would
    /// need another process's authority.
    Assessment {
        /// The assessing process.
        by: Pid,
    },
}

/// The admissibility mode (§7.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    /// The reference must be admissible for repeated sharing: no process-owned storage at all.
    RepeatedSharing,
    /// The reference travels with a transfer unit: references into the unit's region pass.
    Transfer,
}

/// Why a reference may not cross (ADR-011 D.2; the corpus signals `BoundaryViolation`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Violation {
    /// A reference into a process-owned region that does not move with the unit.
    ProcessOwned {
        /// The H1 tag (subdivision) of the offending object.
        tag: Tag,
    },
    /// A reference into an actor-owned region (M3; F-34.3-146).
    ActorOwned,
    /// An owner-bound capability: `Task`, `SharedStorageControl`, `RegionControl`,
    /// `OwnedRegion` (ADR-011 C.5).
    OwnerBound(ClassIndex),
    /// A runtime-protected object of a class the table does not list as a protocol object.
    Runtime(ClassIndex),
    /// An ordinary closure: unrestricted activation (F-34.3-143).
    OrdinaryClosure,
    /// A `Context`.
    Context,
    /// A `TransferResult` outside the publication of its unit (§7.5).
    TransferDescriptorOutsidePublication,
    /// A reference into a unit in escrow (§4.19).
    Escrowed,
    /// A reference into a discarded unit (§4.20.1).
    Discarded,
    /// The walk exceeded [`MAX_DEPTH`] or [`MAX_NODES`].
    TooDeep,
    /// An assessment that would need another process's authority (`#requiresValidation`).
    Indeterminate,
}

impl Violation {
    /// A short description for `BoundaryViolation` message texts.
    pub const fn describe(self) -> &'static str {
        match self {
            Violation::ProcessOwned { .. } => {
                "a process-owned object cannot cross the boundary: only values, shared objects and protocol objects may"
            }
            Violation::ActorOwned => "an actor-owned object cannot cross the boundary",
            Violation::OwnerBound(_) => {
                "an owner-bound capability (Task, SharedStorageControl, RegionControl, OwnedRegion) cannot cross the boundary"
            }
            Violation::Runtime(_) => "a runtime-protected object cannot cross the boundary",
            Violation::OrdinaryClosure => {
                "an ordinary block cannot cross the boundary; convert it with asSafeCallable or asSafeCallableUnder:"
            }
            Violation::Context => "a Context cannot cross the boundary",
            Violation::TransferDescriptorOutsidePublication => {
                "a TransferResult crosses only as the result of a transfer-mode child"
            }
            Violation::Escrowed => "a reference into a unit in escrow cannot cross the boundary",
            Violation::Discarded => "a reference into a discarded unit cannot cross the boundary",
            Violation::TooDeep => "the value is too deeply nested to validate",
            Violation::Indeterminate => "the assessment needs another process's authority",
        }
    }
}

/// The class table of the engine (ADR-011 C.5), built from the well-known classes at start-up
/// with [`BoundaryKinds::from_well_known`]; classes that are not well known (`RegionControl`) are
/// added by name through [`BoundaryKinds::add_owner_bound`] and friends.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BoundaryKinds {
    /// Protocol objects: pass and stop the walk.
    pass: Vec<ClassIndex>,
    /// Owner-bound capabilities: fail with [`Violation::OwnerBound`].
    owner_bound: Vec<ClassIndex>,
    /// Never admissible: fail with [`Violation::Runtime`] (the storage object of a
    /// `SharedStorage`, which is never application-visible).
    reject: Vec<ClassIndex>,
    /// `BlockClosure`.
    closure: Option<ClassIndex>,
    /// `Context`.
    context: Option<ClassIndex>,
    /// `TransferResult`.
    transfer_result: Option<ClassIndex>,
    /// `Metaclass`: the class of every class object's class, so that class objects are
    /// recognised structurally.
    metaclass: Option<ClassIndex>,
}

impl BoundaryKinds {
    /// Builds the table from the image's well-known classes: `lookup(position)` answers the
    /// class index at a position of `mt_core::layout::well_known_classes`, or `None` when the
    /// image lacks the class.
    pub fn from_well_known(lookup: &dyn Fn(usize) -> Option<ClassIndex>) -> BoundaryKinds {
        let collect = |positions: &[usize]| positions.iter().filter_map(|&p| lookup(p)).collect();
        BoundaryKinds {
            pass: collect(&[
                w::FUTURE,
                w::CANCELLATION_CAPABILITY,
                w::PROCESS,
                w::TRANSFER_RECEIVER,
                w::SHARED_REFERENCE,
                w::SAFE_CALLABLE,
                w::COMPILED_METHOD,
                w::COMPILED_BLOCK,
                w::CAPTURE_MANIFEST,
                w::VALUE_DESCRIPTOR,
                w::METACLASS,
                w::CLASS,
                w::OUTCOME,
                w::FAILURE_DESCRIPTION,
                w::CANCELLATION_DESCRIPTION,
                w::TRANSFER_UNIT,
                // ADR-017 A.1: an actor reference crosses every boundary and stops the walk.
                w::ACTOR_REFERENCE,
            ]),
            owner_bound: collect(&[
                w::TASK,
                w::SHARED_STORAGE_CONTROL,
                w::OWNED_REGION,
                w::ACTOR_CONTROL,
            ]),
            // An accepted message never leaves the runtime (ADR-017 A.1).
            reject: collect(&[w::SHARED_STORAGE, w::ACTOR_MESSAGE]),
            closure: lookup(w::BLOCK_CLOSURE),
            context: lookup(w::CONTEXT),
            transfer_result: lookup(w::TRANSFER_RESULT),
            metaclass: lookup(w::METACLASS),
        }
    }

    /// Adds a protocol class (passes, stops the walk).
    pub fn add_pass(&mut self, class: ClassIndex) {
        if !self.pass.contains(&class) {
            self.pass.push(class);
        }
    }

    /// Adds an owner-bound class (fails with [`Violation::OwnerBound`]).
    pub fn add_owner_bound(&mut self, class: ClassIndex) {
        if !self.owner_bound.contains(&class) {
            self.owner_bound.push(class);
        }
    }

    /// Adds a class that never crosses (fails with [`Violation::Runtime`]).
    pub fn add_reject(&mut self, class: ClassIndex) {
        if !self.reject.contains(&class) {
            self.reject.push(class);
        }
    }

    /// Whether `oop` is a class object: an instance of a metaclass.
    fn is_class_object(&self, heap: &Heap, oop: Oop) -> bool {
        let Some(metaclass) = self.metaclass else {
            return false;
        };
        let Some(class) = heap.class_index_of(oop) else {
            return false;
        };
        heap.classes()
            .get(class)
            .is_some_and(|record| heap.class_index_of(record.class_object) == Some(metaclass))
    }
}

/// What the classification of one reference tells the walk to do next.
enum Next {
    /// Admissible as a whole; do not look inside.
    Stop,
    /// Admissible itself; judge every pointer field.
    Descend,
}

fn classify(
    heap: &Heap,
    tables: &AuthorityTables,
    kinds: &BoundaryKinds,
    oop: Oop,
    recipient: Recipient,
    mode: Mode,
) -> Result<Next, Violation> {
    let class = heap.class_index_of(oop);
    // 1. Class rules independent of the tag.
    if let Some(class) = class {
        if kinds.pass.contains(&class) {
            return Ok(Next::Stop);
        }
        if kinds.owner_bound.contains(&class) {
            return Err(Violation::OwnerBound(class));
        }
        if kinds.reject.contains(&class) {
            return Err(Violation::Runtime(class));
        }
        if Some(class) == kinds.closure {
            return Err(Violation::OrdinaryClosure);
        }
        if Some(class) == kinds.context {
            return Err(Violation::Context);
        }
        if Some(class) == kinds.transfer_result {
            return match mode {
                Mode::Transfer => Ok(Next::Descend),
                Mode::RepeatedSharing => Err(Violation::TransferDescriptorOutsidePublication),
            };
        }
    }
    let tag = heap.tag(oop);
    // 2. Completed values and read-only identity objects: look inside.
    if tag == Tag::VALUE {
        return Ok(Next::Descend);
    }
    // 3. Runtime-protected objects: classes pass, everything else is reached by primitives only.
    if tag == Tag::RUNTIME {
        if kinds.is_class_object(heap, oop) {
            return Ok(Next::Stop);
        }
        return Err(match class {
            Some(class) => Violation::Runtime(class),
            None => Violation::Indeterminate,
        });
    }
    // 4. The image's shared domain.
    if tag.0 == IMAGE_SHARED_TAG {
        return Ok(Next::Stop);
    }
    // 5. The owning domain decides.
    let region = tables.region_of_tag(tag);
    let domain = region.and_then(|r| tables.region(r)).map(|r| r.domain);
    match domain {
        Some(Domain::Shared) => Ok(Next::Stop),
        Some(Domain::Process(owner)) => {
            if let Recipient::Transfer { unit, .. } = recipient
                && mode == Mode::Transfer
                && region == Some(unit)
            {
                // An internal reference moves with the unit (§7.5); its own fields are the
                // unit's outgoing references, which transfer acceptance validates (§4.17.2).
                return Ok(Next::Descend);
            }
            match recipient {
                Recipient::Assessment { by } if owner != by.0 || mode == Mode::Transfer => {
                    Err(Violation::Indeterminate)
                }
                _ => Err(Violation::ProcessOwned { tag }),
            }
        }
        Some(Domain::Actor(_)) => {
            // A unit an actor's turn publishes (a request in transfer mode, ADR-017 D.1): its
            // internal references move with it, as for a process's unit.
            if let Recipient::Transfer { unit, .. } = recipient
                && mode == Mode::Transfer
                && region == Some(unit)
            {
                return Ok(Next::Descend);
            }
            Err(Violation::ActorOwned)
        }
        Some(Domain::Escrow) => Err(Violation::Escrowed),
        Some(Domain::Discarded) => Err(Violation::Discarded),
        Some(Domain::Runtime) => Err(match class {
            Some(class) => Violation::Runtime(class),
            None => Violation::Indeterminate,
        }),
        None => match recipient {
            Recipient::Assessment { .. } => Err(Violation::Indeterminate),
            _ => Err(Violation::ProcessOwned { tag }),
        },
    }
}

/// Validates that `root` may cross to `recipient` in `mode` (§7; ADR-011 D.2) against the tables
/// every worker shares (one read lock for the walk; the installed [`BoundaryKinds`] are the
/// tables'). Allocates nothing on the heap; bounded by [`MAX_DEPTH`] and [`MAX_NODES`].
pub fn validate(
    heap: &Heap,
    tables: &crate::shared_tables::SharedTables,
    root: Oop,
    recipient: Recipient,
    mode: Mode,
) -> Result<(), Violation> {
    // A reference-free value (ADR-016 §2) needs no table: admitted before the read lock.
    if heap.is_reference_free(root) {
        return Ok(());
    }
    let tables = tables.read();
    validate_in(
        heap,
        &tables,
        tables.boundary_kinds(),
        root,
        recipient,
        mode,
    )
}

/// [`validate`] over plain tables and an explicit class table (the engine proper).
pub fn validate_in(
    heap: &Heap,
    tables: &AuthorityTables,
    kinds: &BoundaryKinds,
    root: Oop,
    recipient: Recipient,
    mode: Mode,
) -> Result<(), Violation> {
    if !root.is_reference() {
        return Ok(());
    }
    // A reference-free completed value (ADR-016 §2, FORMAT bit 14) holds no identity reference
    // at any depth: admissible at once for every recipient and mode, whatever its size and
    // depth, without the walk and without allocating its stack.
    if heap.is_reference_free(root) {
        return Ok(());
    }
    // The common cases — a shared object, a protocol object, an owned object — need no stack.
    match classify(heap, tables, kinds, root, recipient, mode)? {
        Next::Stop => return Ok(()),
        Next::Descend => {}
    }
    if !heap.format(root).holds_oops() {
        return Ok(());
    }
    let mut stack: Vec<(Oop, u32)> = Vec::new();
    let mut visited: HashSet<u64> = HashSet::new();
    visited.insert(root.raw());
    let mut nodes = 1usize;
    push_fields(heap, root, 1, &mut stack);
    while let Some((oop, depth)) = stack.pop() {
        if !oop.is_reference() || !visited.insert(oop.raw()) {
            continue;
        }
        nodes += 1;
        if depth > MAX_DEPTH || nodes > MAX_NODES {
            return Err(Violation::TooDeep);
        }
        match classify(heap, tables, kinds, oop, recipient, mode)? {
            Next::Stop => {}
            Next::Descend => {
                if heap.format(oop).holds_oops() {
                    push_fields(heap, oop, depth + 1, &mut stack);
                }
            }
        }
    }
    Ok(())
}

/// Pushes the fields of `oop` that the walk must judge. A reference-free part is admissible as
/// a whole and costs the bounds nothing: it is never pushed, visited or counted, so `MAX_DEPTH`
/// and `MAX_NODES` bound only the values that embed identity references (ADR-016 §2).
fn push_fields(heap: &Heap, oop: Oop, depth: u32, stack: &mut Vec<(Oop, u32)>) {
    for i in 0..heap.len(oop) {
        let field = heap.slot(oop, i);
        if field.is_reference() && !heap.is_reference_free(field) {
            stack.push((field, depth));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mt_core::layout::FIRST_DYNAMIC_TAG;
    use mt_core::{AllocationClass, Branch, Format, WorkerId};
    use mt_heap::{AllocRequest, ClassRecord, HeapConfig, RootSet};

    const OBJECT: usize = 1;
    const METACLASS: usize = 2;
    const META_OF_THING: usize = 3;
    const THING: usize = 4;
    const FUTURE: usize = 5;
    const TASK: usize = 6;
    const CLOSURE: usize = 7;
    const CONTEXT: usize = 8;
    const RESULT: usize = 9;
    const PROCESS: usize = 10;
    const ARRAY: usize = 11;
    const SHARED_STORAGE: usize = 12;

    struct World {
        heap: Heap,
        roots: RootSet,
        tables: AuthorityTables,
        kinds: BoundaryKinds,
        a: RegionId,
        b: RegionId,
        class_objects: Vec<Oop>,
    }

    fn class(i: usize) -> ClassIndex {
        ClassIndex::new(i as u32).unwrap()
    }

    impl World {
        fn new() -> World {
            World::with_words(1 << 14, 1 << 18)
        }

        /// A world whose heap collects only above `initial_words` (the tests that build large
        /// graphs keep their oops in locals, so they size the heap to never collect).
        fn with_words(initial_words: usize, max_words: usize) -> World {
            let mut heap = Heap::new(HeapConfig {
                initial_words,
                max_words,
                ..HeapConfig::default()
            });
            let mut roots = RootSet::new();
            for i in 0..=SHARED_STORAGE {
                let record = ClassRecord {
                    name_symbol: Oop::NULL,
                    class_object: Oop::NULL,
                    format: Format::Pointers,
                    branch: Branch::Identity,
                    instance_size: 0,
                    superclass: None,
                    descriptor: None,
                };
                let index = heap.classes_mut().define(record).unwrap();
                assert_eq!(index, class(i));
            }
            // Class objects: `Thing`'s class object is an instance of META_OF_THING, whose class
            // object is an instance of METACLASS.
            let mut class_objects = vec![Oop::NULL; SHARED_STORAGE + 1];
            for (i, meta) in [(THING, META_OF_THING), (META_OF_THING, METACLASS)] {
                let req = AllocRequest::pointers(class(meta), 1).with_tag(Tag::RUNTIME);
                let oop = heap.alloc(WorkerId(0), &mut roots, req).unwrap();
                roots.push(oop);
                class_objects[i] = oop;
                let mut record = heap.classes().get(class(i)).unwrap();
                record.class_object = oop;
                heap.classes_mut().set(class(i), record).unwrap();
            }
            // `nil` lives in the image's shared region like every boot-created instance.
            let nil = {
                let req = AllocRequest::pointers(class(OBJECT), 0).with_tag(Tag(IMAGE_SHARED_TAG));
                heap.alloc(WorkerId(0), &mut roots, req).unwrap()
            };
            roots.push(nil);
            heap.set_nil(nil);
            let mut tables = AuthorityTables::new();
            let a = tables.create_region(Domain::Process(1));
            let b = tables.create_region(Domain::Process(2));
            let lookup = |position: usize| -> Option<ClassIndex> {
                match position {
                    w::FUTURE => Some(class(FUTURE)),
                    w::TASK => Some(class(TASK)),
                    w::BLOCK_CLOSURE => Some(class(CLOSURE)),
                    w::CONTEXT => Some(class(CONTEXT)),
                    w::TRANSFER_RESULT => Some(class(RESULT)),
                    w::PROCESS => Some(class(PROCESS)),
                    w::METACLASS => Some(class(METACLASS)),
                    w::SHARED_STORAGE => Some(class(SHARED_STORAGE)),
                    _ => None,
                }
            };
            let kinds = BoundaryKinds::from_well_known(&lookup);
            World {
                heap,
                roots,
                tables,
                kinds,
                a,
                b,
                class_objects,
            }
        }

        fn object(&mut self, class_index: usize, tag: Tag, fields: &[Oop]) -> Oop {
            let req = AllocRequest::pointers(class(class_index), fields.len()).with_tag(tag);
            let oop = self.heap.alloc(WorkerId(0), &mut self.roots, req).unwrap();
            for (i, &f) in fields.iter().enumerate() {
                self.heap.set_slot(oop, i, f);
            }
            self.roots.push(oop);
            oop
        }

        fn value(&mut self, fields: &[Oop]) -> Oop {
            let req = AllocRequest::pointers(class(ARRAY), fields.len())
                .in_branch(Branch::Value)
                .in_class(AllocationClass::Application);
            let oop = self.heap.alloc(WorkerId(0), &mut self.roots, req).unwrap();
            for (i, &f) in fields.iter().enumerate() {
                self.heap.set_slot(oop, i, f);
            }
            self.heap.complete_value(oop, 7).unwrap();
            self.roots.push(oop);
            oop
        }

        fn tag_a(&self) -> Tag {
            self.tables.root_tag(self.a)
        }

        fn tag_b(&self) -> Tag {
            self.tables.root_tag(self.b)
        }

        fn check(&self, root: Oop, recipient: Recipient, mode: Mode) -> Result<(), Violation> {
            validate_in(&self.heap, &self.tables, &self.kinds, root, recipient, mode)
        }

        fn shared(&self, root: Oop) -> Result<(), Violation> {
            self.check(root, Recipient::Shared, Mode::RepeatedSharing)
        }
    }

    #[test]
    fn immediates_values_and_shared_objects_pass() {
        let mut w = World::new();
        assert_eq!(w.shared(Oop::small_integer(42).unwrap()), Ok(()));
        assert_eq!(w.shared(Oop::character(65).unwrap()), Ok(()));
        assert_eq!(w.shared(Oop::NULL), Ok(()));
        let nil = w.heap.nil();
        assert_eq!(w.shared(nil), Ok(()), "nil is a shared object");
        let one = Oop::small_integer(1).unwrap();
        let value = w.value(&[one, one]);
        assert_eq!(w.shared(value), Ok(()));
        let shared = w.object(THING, Tag(IMAGE_SHARED_TAG), &[]);
        assert_eq!(w.shared(shared), Ok(()));
        // A read-only literal array of literals and nested values.
        let inner = w.value(&[one]);
        let literal = w.object(ARRAY, Tag::VALUE, &[one, inner, shared]);
        assert_eq!(w.shared(literal), Ok(()));
        for recipient in [
            Recipient::Child(Pid(1)),
            Recipient::Repeated,
            Recipient::Assessment { by: Pid(1) },
        ] {
            assert_eq!(w.check(value, recipient, Mode::RepeatedSharing), Ok(()));
            assert_eq!(w.check(literal, recipient, Mode::RepeatedSharing), Ok(()));
        }
    }

    #[test]
    fn process_owned_objects_fail_even_for_their_owner() {
        let mut w = World::new();
        let tag_a = w.tag_a();
        let owned = w.object(THING, tag_a, &[]);
        assert_eq!(w.shared(owned), Err(Violation::ProcessOwned { tag: tag_a }));
        assert_eq!(
            w.check(owned, Recipient::Child(Pid(1)), Mode::RepeatedSharing),
            Err(Violation::ProcessOwned { tag: tag_a }),
            "the creator's own objects do not cross into a child"
        );
        assert_eq!(
            w.check(owned, Recipient::Repeated, Mode::RepeatedSharing),
            Err(Violation::ProcessOwned { tag: tag_a })
        );
        // A value embedding an owned identity reference fails through the value (§6.8.4).
        let embedding = w.value(&[owned]);
        assert_eq!(
            w.shared(embedding),
            Err(Violation::ProcessOwned { tag: tag_a })
        );
        let literal = w.object(ARRAY, Tag::VALUE, &[Oop::small_integer(3).unwrap(), owned]);
        assert_eq!(
            w.shared(literal),
            Err(Violation::ProcessOwned { tag: tag_a })
        );
        // An unknown tag is an owned object the tables do not know.
        let stray = w.object(THING, Tag(99), &[]);
        assert_eq!(
            w.shared(stray),
            Err(Violation::ProcessOwned { tag: Tag(99) })
        );
    }

    #[test]
    fn protocol_objects_stop_the_walk_and_capabilities_fail() {
        let mut w = World::new();
        let tag_a = w.tag_a();
        let owned = w.object(THING, tag_a, &[]);
        // A Future holding an owned payload passes: the engine never looks behind it.
        let future = w.object(FUTURE, Tag::RUNTIME, &[owned]);
        assert_eq!(w.shared(future), Ok(()));
        let value = w.value(&[future]);
        assert_eq!(w.shared(value), Ok(()));
        // A Process object is process-tagged yet passes (non-authorising reference).
        let process = w.object(PROCESS, tag_a, &[owned]);
        assert_eq!(w.shared(process), Ok(()));
        // Owner-bound: the class decides whatever the tag.
        let task = w.object(TASK, Tag::RUNTIME, &[]);
        assert_eq!(w.shared(task), Err(Violation::OwnerBound(class(TASK))));
        let task_in_value = w.value(&[task]);
        assert_eq!(
            w.shared(task_in_value),
            Err(Violation::OwnerBound(class(TASK)))
        );
        // Reject list: the storage object itself.
        let storage = w.object(SHARED_STORAGE, Tag::RUNTIME, &[]);
        assert_eq!(
            w.shared(storage),
            Err(Violation::Runtime(class(SHARED_STORAGE)))
        );
        // Closures and contexts, whatever their tag.
        let closure = w.object(CLOSURE, tag_a, &[]);
        assert_eq!(w.shared(closure), Err(Violation::OrdinaryClosure));
        let shared_closure = w.object(CLOSURE, Tag(IMAGE_SHARED_TAG), &[]);
        assert_eq!(w.shared(shared_closure), Err(Violation::OrdinaryClosure));
        let context = w.object(CONTEXT, Tag::RUNTIME, &[]);
        assert_eq!(w.shared(context), Err(Violation::Context));
        // Unknown runtime-protected objects never cross; class objects do.
        let runtime = w.object(THING, Tag::RUNTIME, &[]);
        assert_eq!(w.shared(runtime), Err(Violation::Runtime(class(THING))));
        let thing_class = w.class_objects[THING];
        assert_eq!(w.shared(thing_class), Ok(()), "a class object passes");
        let thing_metaclass = w.class_objects[META_OF_THING];
        assert_eq!(w.shared(thing_metaclass), Ok(()), "a metaclass passes");
    }

    #[test]
    fn transfer_mode_admits_references_into_the_unit() {
        let mut w = World::new();
        let tag_a = w.tag_a();
        let tag_b = w.tag_b();
        let unit = w.a;
        let inside = w.object(THING, tag_a, &[]);
        let outside = w.object(THING, tag_b, &[]);
        let transfer = Recipient::Transfer {
            unit,
            recipient: Domain::Process(2),
        };
        assert_eq!(w.check(inside, transfer, Mode::Transfer), Ok(()));
        assert_eq!(
            w.check(outside, transfer, Mode::Transfer),
            Err(Violation::ProcessOwned { tag: tag_b })
        );
        // A root inside the unit referring (through a value) to an outside object fails.
        let bridge = w.value(&[outside]);
        assert_eq!(
            w.check(bridge, transfer, Mode::Transfer),
            Err(Violation::ProcessOwned { tag: tag_b })
        );
        // The walk descends into the unit: an outgoing reference from a unit object to
        // storage outside the unit is the unit's outgoing reference (§4.17.2) and fails,
        // while a chain of unit objects passes.
        let leaking = w.object(THING, tag_a, &[outside]);
        assert_eq!(
            w.check(leaking, transfer, Mode::Transfer),
            Err(Violation::ProcessOwned { tag: tag_b })
        );
        let chained = w.object(THING, tag_a, &[inside]);
        assert_eq!(w.check(chained, transfer, Mode::Transfer), Ok(()));
        // The TransferResult descriptor is admissible only in transfer mode.
        let result = w.object(RESULT, Tag::VALUE, &[inside]);
        assert_eq!(w.check(result, transfer, Mode::Transfer), Ok(()));
        assert_eq!(
            w.shared(result),
            Err(Violation::TransferDescriptorOutsidePublication)
        );
        assert_eq!(
            w.check(result, Recipient::Repeated, Mode::RepeatedSharing),
            Err(Violation::TransferDescriptorOutsidePublication)
        );
        // Repeated sharing never admits owned storage, unit or not.
        assert_eq!(
            w.check(inside, transfer, Mode::RepeatedSharing),
            Err(Violation::ProcessOwned { tag: tag_a })
        );
    }

    #[test]
    fn escrowed_discarded_and_actor_domains_fail() {
        let mut w = World::new();
        let escrow = w.tables.create_region(Domain::Escrow);
        let discarded = w.tables.create_region(Domain::Discarded);
        let actor = w.tables.create_region(Domain::Actor(ActorId::new(7, 0)));
        let shared = w.tables.create_region(Domain::Shared);
        let in_escrow = w.object(THING, w.tables.root_tag(escrow), &[]);
        let in_discard = w.object(THING, w.tables.root_tag(discarded), &[]);
        let in_actor = w.object(THING, w.tables.root_tag(actor), &[]);
        let in_shared = w.object(THING, w.tables.root_tag(shared), &[]);
        assert_eq!(w.shared(in_escrow), Err(Violation::Escrowed));
        assert_eq!(w.shared(in_discard), Err(Violation::Discarded));
        assert_eq!(w.shared(in_actor), Err(Violation::ActorOwned));
        assert_eq!(w.shared(in_shared), Ok(()));
        assert_eq!(
            w.check(
                in_escrow,
                Recipient::Assessment { by: Pid(1) },
                Mode::Transfer
            ),
            Err(Violation::Escrowed)
        );
    }

    #[test]
    fn assessment_is_indeterminate_where_it_would_need_authority() {
        let mut w = World::new();
        let tag_a = w.tag_a();
        let tag_b = w.tag_b();
        let mine = w.object(THING, tag_a, &[]);
        let theirs = w.object(THING, tag_b, &[]);
        let by_one = Recipient::Assessment { by: Pid(1) };
        assert_eq!(
            w.check(mine, by_one, Mode::RepeatedSharing),
            Err(Violation::ProcessOwned { tag: tag_a }),
            "the assessing process knows its own objects are inadmissible"
        );
        assert_eq!(
            w.check(theirs, by_one, Mode::RepeatedSharing),
            Err(Violation::Indeterminate)
        );
        assert_eq!(
            w.check(mine, by_one, Mode::Transfer),
            Err(Violation::Indeterminate),
            "whether an owned object travels with a unit is decided at publication"
        );
        let stray = w.object(THING, Tag(77), &[]);
        assert_eq!(
            w.check(stray, by_one, Mode::RepeatedSharing),
            Err(Violation::Indeterminate)
        );
        let future = w.object(FUTURE, Tag::RUNTIME, &[theirs]);
        assert_eq!(w.check(future, by_one, Mode::RepeatedSharing), Ok(()));
    }

    #[test]
    fn deep_and_wide_values_with_identity_references_hit_the_limits() {
        // Each chain embeds an identity reference (an object of the shared domain, admissible)
        // at its bottom, so no value of it is reference-free and the walk bounds it (ADR-016 §2:
        // `MAX_DEPTH` and `MAX_NODES` keep bounding values with identity references).
        let mut w = World::with_words(1 << 22, 1 << 23);
        let shared = w.object(THING, Tag(IMAGE_SHARED_TAG), &[]);
        let mut chain = w.value(&[shared]);
        for _ in 0..(MAX_DEPTH + 2) {
            chain = w.value(&[chain]);
        }
        assert!(!w.heap.is_reference_free(chain));
        assert_eq!(w.shared(chain), Err(Violation::TooDeep));
        let mut shallow = w.value(&[shared]);
        for _ in 0..(MAX_DEPTH / 2) {
            shallow = w.value(&[shallow]);
        }
        assert_eq!(w.shared(shallow), Ok(()));
        // Sharing is visited once: a DAG of values is cheap and never TooDeep by node count.
        let leaf = w.value(&[shared]);
        let mut level = vec![leaf; 8];
        for _ in 0..10 {
            let next: Vec<Oop> = (0..8).map(|_| w.value(&level)).collect();
            level = next;
        }
        let root = w.value(&level);
        assert_eq!(w.shared(root), Ok(()));
        // More distinct identity-bearing values than MAX_NODES: TooDeep by node count.
        let wide: Vec<Oop> = (0..MAX_NODES / 1000 + 1)
            .map(|_| {
                let row: Vec<Oop> = (0..1000).map(|_| w.value(&[shared])).collect();
                w.value(&row)
            })
            .collect();
        let root = w.value(&wide);
        assert_eq!(w.shared(root), Err(Violation::TooDeep));
    }

    #[test]
    fn reference_free_values_pass_without_the_walk() {
        // ADR-016 §2: a completed value marked reference-free (FORMAT bit 14) is admitted at
        // once for every recipient and mode, however deep or wide it is.
        let mut w = World::with_words(1 << 22, 1 << 23);
        let one = Oop::small_integer(1).unwrap();
        let nil = w.heap.nil();
        let mut deep = w.value(&[one, nil]);
        for _ in 0..(MAX_DEPTH as usize * 100) {
            deep = w.value(&[deep, one]);
        }
        assert!(
            w.heap.is_reference_free(deep),
            "completion marked every link"
        );
        let mut wide_parts = Vec::new();
        for _ in 0..(MAX_NODES / 1000 + 1) {
            let row: Vec<Oop> = (0..1000)
                .map(|i| w.value(&[Oop::small_integer(i).unwrap()]))
                .collect();
            wide_parts.push(w.value(&row));
        }
        let wide = w.value(&wide_parts);
        assert!(w.heap.is_reference_free(wide));
        let unit = w.a;
        for root in [deep, wide] {
            for (recipient, mode) in [
                (Recipient::Shared, Mode::RepeatedSharing),
                (Recipient::Child(Pid(1)), Mode::RepeatedSharing),
                (Recipient::Repeated, Mode::RepeatedSharing),
                (Recipient::Assessment { by: Pid(1) }, Mode::RepeatedSharing),
                (Recipient::Assessment { by: Pid(1) }, Mode::Transfer),
                (
                    Recipient::Transfer {
                        unit,
                        recipient: Domain::Process(2),
                    },
                    Mode::Transfer,
                ),
            ] {
                assert_eq!(w.check(root, recipient, mode), Ok(()), "{recipient:?}");
            }
        }
        // As a part of a value with identity references, a reference-free value is neither
        // walked nor counted: the shallow identity-bearing root passes, its reference-free
        // parts far beyond both bounds.
        let shared = w.object(THING, Tag(IMAGE_SHARED_TAG), &[]);
        let mixed = w.value(&[shared, deep, wide]);
        assert!(!w.heap.is_reference_free(mixed));
        assert_eq!(w.shared(mixed), Ok(()));
        // The walk still judges every identity reference beside them.
        let owned = w.object(THING, w.tag_a(), &[]);
        let leaking = w.value(&[deep, owned]);
        assert!(!w.heap.is_reference_free(leaking));
        assert_eq!(
            w.shared(leaking),
            Err(Violation::ProcessOwned { tag: w.tag_a() })
        );
        // Read-only identity objects are identity references: never marked, always walked.
        let literal = w.object(ARRAY, Tag::VALUE, &[one, owned]);
        let over_literal = w.value(&[literal]);
        assert!(!w.heap.is_reference_free(over_literal));
        assert_eq!(
            w.shared(over_literal),
            Err(Violation::ProcessOwned { tag: w.tag_a() })
        );
    }

    #[test]
    fn kinds_can_be_extended_by_class() {
        let mut w = World::new();
        let runtime = w.object(THING, Tag::RUNTIME, &[]);
        assert_eq!(w.shared(runtime), Err(Violation::Runtime(class(THING))));
        w.kinds.add_owner_bound(class(THING));
        assert_eq!(w.shared(runtime), Err(Violation::OwnerBound(class(THING))));
        let mut kinds = BoundaryKinds::default();
        kinds.add_pass(class(THING));
        kinds.add_pass(class(THING));
        kinds.add_reject(class(ARRAY));
        kinds.add_reject(class(ARRAY));
        assert_eq!(kinds.pass, vec![class(THING)]);
        assert_eq!(kinds.reject, vec![class(ARRAY)]);
        assert_eq!(
            validate_in(
                &w.heap,
                &w.tables,
                &kinds,
                runtime,
                Recipient::Shared,
                Mode::RepeatedSharing
            ),
            Ok(())
        );
        assert!(
            Violation::OrdinaryClosure
                .describe()
                .contains("asSafeCallable or asSafeCallableUnder:")
        );
        assert_eq!(w.tag_a(), Tag(FIRST_DYNAMIC_TAG));
    }
}
