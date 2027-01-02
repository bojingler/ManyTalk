//! Slot layouts of the runtime-protected objects that the image builder writes and the
//! interpreter reads.
//!
//! The corpus declares `Behavior`, `Class`, `Metaclass`, `CompiledMethod`, `CompiledBlock`,
//! `BlockClosure`, `Process`, `Context`, `SafeCallable` and `SystemDictionary` without instance
//! variables (ADR-004, corpus vocabulary): their state is runtime-protected (H1 tag
//! [`crate::Tag::RUNTIME`], ADR-002) and reached only through primitives. This module is the
//! single source of truth for the slot indices of those objects, shared by `mt-boot` (which
//! creates them while lowering a boot plan into a heap) and `mt-interp` (which reads them).
//! Compiled-code slots are defined by `mt_bytecode::layout` (ADR-005).
//!
//! Every constant is a slot index into a pointer object unless stated otherwise. Changing an
//! index is an image-format change: bump [`RUNTIME_LAYOUT_VERSION`], write the same number into
//! `corpus/Kernel-Objects/runtime-layout.st` and amend ADR-005.

use crate::Format;

/// Version of the runtime object layouts, recorded in the image flags by the builder.
///
/// 2 since milestone M2 slice 0 (ADR-011 C.1–C.2, ADR-005 amendment): the well-known classes
/// 32–49, the facility layouts ([`future_object`] to [`transfer_receiver`]),
/// [`process_object::BAND`] and [`exception_object::CAUSE`].
///
/// 3 since ADR-016 §2–3 and milestone M3, one shared bump (ADR-005 notes "runtime layout
/// version 3"; ADR-017 H): FORMAT bit 14 of H0 is the reference-free mark
/// (`crate::Header0::REFERENCE_FREE`), the class object gained
/// [`class_object::EXPORT_PROJECTION`] (16 runtime slots), the descriptor [`export_projection`]
/// and the value [`projected_description`] are new layouts, the well-known classes 50–51 are
/// `ExportProjection` and `ProjectedDescription` (ADR-016) and 52–59 the actor classes
/// (ADR-017 A.1), with the actor layouts ([`actor_reference`] to [`actor_spec`]), the
/// persisted actor table ([`actor_table_entry`], persisted root 1) and the authority marks
/// `{ regionCount. nextTag }` (persisted root 2), both present only in an image that carries
/// actors (ADR-017 H).
///
/// 4 since milestone M4 slice 0, freeing actor records (ADR-017 amendment "M4 slice 0, D17";
/// ADR-005 notes "runtime layout version 4"): an actor id is a slot and its generation, packed
/// into the `ACTOR` slots of [`actor_reference`] and [`actor_control`] like a child index;
/// [`actor_reference`] lost its unused `STATE` slot (two slots); persisted root 1 holds the
/// accepting actors only, each named by its reference's id rather than by its position; and
/// persisted root 2 is `{ regionCount. nextTag. actorSlots }` ([`session_marks`]), present
/// whenever the session ever had an actor.
///
/// 5 since slice M4.0, the vocabulary of structured execution (ADR-018 A.1–A.2; ADR-005 notes
/// "runtime layout version 5"): the well-known classes 60–73 ([`well_known_classes::TASK_SCOPE`]
/// to `AllocationDelegationDepthExceeded`); the layouts [`task_scope`],
/// [`scoped_result`], [`child_authority`], [`borrow_lease`], [`allocation_lease`],
/// [`borrow_request`], [`allocation_request`] and [`structured_failure`]; an `ORIGIN` slot beside
/// every outcome slot that can hold a packed minimal failure — [`future_object::ORIGIN`] (its
/// `KIND` moves to slot 4), [`scoped_result::ORIGIN`], [`transfer_receiver::ORIGIN`] — because
/// the packed record no longer carries the 48-bit pid of its origin (ADR-018 A.1); and the hidden
/// [`footprint_descriptor_object::LEASE`] slot of a footprint descriptor.
///
/// 6 since slice A9, default allocation leases without a redelegation depth (ADR-018 amendment
/// A9.3–A9.4; ADR-005 notes "runtime layout version 6"): slot 2 of an [`allocation_request`] is
/// its `MODE` (`nil`, `#nondelegable` or `#private`) instead of a depth, slot 4 of an
/// [`allocation_lease`] handle its `KIND` (`#explicit`, `#nondelegable` or `#default`) instead of
/// the remaining depth, and the well-known class 73, `AllocationDelegationDepthExceeded`, is gone
/// (the last position, so no other moves).
///
/// 7 since slice M5.0, the vocabulary of transactions (ADR-019 A.2; ADR-005 notes "runtime layout
/// version 7"): every [`global_binding`] gains its [`global_binding::OREC`] — the inline orec of a
/// `var` binding's `VALUE`, D.1's fallback that the stripe measurement WS-T2.0 took (a sealed
/// binding's stays `Unlocked(0)` and is never read) —, the layouts [`transaction_failure`] and
/// [`shared_region`] are new, and the well-known classes 73–75 are `TransactionFailure`,
/// `AccessSuspended` and `SharedRegion` (appended, so no other moves).
///
/// 8 since slice M7.0, the vocabulary of the first outcome (ADR-021 F.1, G.2; ADR-005 notes
/// "runtime layout version 8"): the metaclass's declarations record
/// ([`class_object::CLASS_SIDE_DECLARATIONS`]) holds `{ name. form }` pairs — each entry a
/// read-only two-slot Array of a class-side binding's name Symbol and its form Symbol (`#var`;
/// `#local`, `#dynamic` and `#once` once WS-B7.1 lowers the forms of §4.9.1) — instead of the
/// bare Symbols of the `var` names. Every entry the lowering writes in M7.0 is `{ name. #var }`,
/// so nothing behaves differently; no slot index, object size, well-known class or header bit
/// changed, and the image format (1) and bytecode (2) versions are unchanged.
///
/// 9 since slice WS-A11.3, the ASCII kind (ADR-021 E.4 b; the ADR-001 amendment; ADR-005 notes
/// "runtime layout version 9"): FORMAT bits 8–13 of H0 take a sixth format kind,
/// `variableByteAscii` (`crate::Format::BYTES_ASCII_KIND`, 33: the `Bytes` kind with bit 13 set)
/// — a completed byte value whose bytes are all ASCII, written by completion only —, which an
/// image built by this layout carries
/// on its ASCII strings, symbols and byte arrays and which a binary of layout 8 would read as a
/// corrupt header. An image of layout 8 is still read correctly — its values carry the plain
/// `Bytes` kind, "not known to be all ASCII" —, but `manytalk verify` refuses it (layout
/// mismatch) and `manytalk build` rebuilds it, as for every layout change. No slot index, object
/// size or well-known class changed; the image format (1) and bytecode (2) versions are
/// unchanged.
///
/// 10 since slice WS-W2.1, the collector's weak policy (ADR-023 B.2, D.2; the owner's decision
/// D47, question 3; ADR-001's and ADR-005's notes "runtime layout version 10"): the weak format,
/// kind 4, means what B.2's table says of a weak object's tag — the runtime's tables (tag 0)
/// allocation-weak, region 0 and the shared regions strong, a private region's application-weak
/// (an identity referent nothing else reaches cleared, a value kept) unless it is lent or its
/// owner is inside a transaction attempt at the collection —, where a binary of layout 9 clears
/// every weak slot by allocation alone, values and shared storage included, and would load an
/// image of layout 10 without a word (the loader compares the image format only). `WeakArray` is
/// the corpus's first class of the weak shape. An image of layout 9 is still read — it holds no
/// weak object of an application's, no corpus class having had the shape —, but `manytalk verify`
/// refuses it (layout mismatch) and `manytalk build` rebuilds it; a server's binary is swapped
/// only with a fresh image. No slot index, object size, header bit or well-known class changed;
/// the image format (1) and bytecode (2) versions are unchanged. Slice WS-W2.2 adds the format
/// kind 5, the ephemeron (`crate::Format::Ephemeron`, ADR-023 D.1), at the same version (D.2:
/// no binary of layout 10 had been released when it merged; images are rebuilt across the window,
/// as at every layout change in a milestone): `Ephemeron` is the corpus's first class of the
/// shape, which a binary of layout 10 without the kind would read as a corrupt header.
///
/// 11 since slice WS-PF6, the resized objects (the administrator's decision D205; round PF's C2;
/// ADR-001's and ADR-006's notes of slice WS-PF6): H0 bit 7, one of ADR-006 hook 2's two
/// reserved barrier bits until then, is RESIZED — `basicResize:` shrank the object, whose logical
/// length lives in its dropped tail (`crate::Header0::RESIZED`) —, which an image built by this
/// layout carries on the resized objects it holds and which a binary of layout 10 ignores,
/// reading such an object at its physical size (its world table was never saved). An image of
/// layout 10 is still read correctly — no object of it carries the bit —, but `manytalk verify`
/// refuses it (layout mismatch) and `manytalk build` rebuilds it. No slot index, object size or
/// well-known class changed; the image format (1) and bytecode (2) versions are unchanged.
///
/// 12 since 0.9.0's first batch, with **image format 2** (ADR-038 B, ADR-039 G; the
/// administrator's decision D201): the symbol table is hashed ([`symbol_table`], three slots;
/// slice WS-S1) and every method dictionary is ([`method_dictionary`], the same three slots with
/// another meaning; slice WS-M1). The loader compares the format, so that an image of format 1 —
/// every image of a layout below 12 — is refused with the remedy and none is misread; it is
/// rebuilt from its sources. The bytecode version stays 2.
///
/// 14 since array literals are values (ADR-042; spec §1.11), with **image format 3**; 13 is not used
/// on this line of versions. `LiteralArray` is appended to the well-known classes
/// ([`well_known_classes::LITERAL_ARRAY`]), and the literal of an array in a literal frame is a
/// completed value of that class where it was a read-only `Array`. The loader compares the format, so
/// that an image of format 2, whose literals would keep their old meaning, is refused with the
/// remedy. No header bit and no format kind changed; the bytecode version stays 2.
///
/// The same version carries what restart offers need (ADR-041 M; spec §19.12), which no image of
/// layout 14 was released without: three more well-known classes
/// ([`well_known_classes::OFFER_DESCRIPTION`] and the two after it) with their objects
/// ([`offer_description`], [`live_offer`], [`answer_plan`]); the runtime's slot
/// [`exception_object::LAPSED_OFFER`], by which the slots of `Exception`'s subclasses move
/// ([`structured_failure`], [`transaction_failure`]); three slots after
/// [`failure_description::ORIGIN`], two after [`exception_escape_schema::CAUSAL_LIMIT`], and two
/// fields of the value class `CapturePlan`.
///
/// 15 since TESSERA was merged, with **image format 4**: the stand-in of a remote object
/// (slice tessera-hood-standin; ADR-T01 B.1, D.1–D.4, F row H1; the decision T10; ADR-001's and
/// ADR-005's notes "runtime layout version 15"; versions 11 and 13 of TESSERA's own before that,
/// the first a number that is the resized objects' here, the second not used): H0 bit 6
/// is `REMOTE` (`crate::Header0::REMOTE`) — an object of a `RemoteObject` subclass's class,
/// identity branch, `Bytes` of the [`stand_in`] layout, tag 1 —, which a binary of layout 14 would
/// read as a reserved bit set and send to as an ordinary object of that class, reading a byte body
/// as the class's slots; and the well-known classes 80–81 are `RemoteObject` and `RemoteStandIn`
/// (appended, so no other moves). The loader compares the format, so that a binary of layout 14
/// refuses such an image; and an image of format 3 is refused with the remedy, though it holds no
/// stand-in. No slot index or object size changed, and the bytecode version stays 2.
///
/// 16 since the slots of a shared storage are registered in ranges (Foundation §4.14.1; ADR-005's
/// note "runtime layout version 16"), with **image format 4**. A
/// [`footprint_descriptor_object`] has a third hidden slot, [`footprint_descriptor_object::COVERED`]:
/// what the footprint covers as long as it is registered, which reflection does not show. Its `TARGET`
/// is a temporary footprint's alone since then, and its `PARTS` a union's. A [`shared_storage_control`] has
/// the list of its registrations and their number, and its `PRINCIPAL`, like the storage's `MANAGER`,
/// may name an actor; [`session_marks`] have the number of the footprints issued; a
/// [`structured_failure`] has [`structured_failure::BODY_FAILURE`], what a scope failure keeps of
/// the failure of its body. The kernel in an image of layout 14 reads `TARGET` and `PARTS` itself,
/// and would answer `nil` for an object that is there. The loader compares the format, so that such
/// an image, whose format is 3, is refused with the remedy. No header bit, format kind or
/// well-known class is new; the bytecode version stays 2.
///
/// 17 since a Float that fits is an immediate ([`crate::Oop::small_float`]; ADR-001's amendment on
/// SmallFloats), with **image format 5**. An object of class `Float` holds one that doesn't fit, and the
/// class is the class table's for the immediates of that tag too. The loader compares the format, so
/// that an image of format 4, in which every Float is an object, is refused with the remedy. No slot,
/// header bit, format kind or well-known class changed; the bytecode version stays 2.
///
/// The same version, which no release has had yet, gives a [`transfer_receiver`] two slots more,
/// [`transfer_receiver::DOMAIN`] and [`transfer_receiver::REGION`] (Foundation §4.17.5, §4.19.2).
///
/// 18 since an activation's variables and the view of it are two objects (Foundation §28.1; ADR-005's amendment): an
/// [`environment`], of the new well-known class 82, and a [`context`] of five slots. The image format stays 5, which no
/// release has had yet; an image has neither object, since no process travels in one.
pub const RUNTIME_LAYOUT_VERSION: u16 = 18;

/// Ownership tags (H1 LEAF_SUBDIVISION, ADR-002) of the objects an image contains. `0` is
/// runtime-protected and `1` a completed value (`crate::Tag`); this is the first ordinary
/// subdivision: the boot-created **shared region** that holds global bindings, class-side state
/// and the identity objects the image builder instantiates (`Smalltalk`, `Processor`,
/// `Transcript`). `mt-authority` registers it at start-up as subdivision 2 of a region in the
/// `Shared` domain; process-owned regions receive tags from [`FIRST_DYNAMIC_TAG`] upwards. Until
/// M2 introduces versioned cells, accesses to this region are plain single-worker accesses.
pub const IMAGE_SHARED_TAG: u32 = 2;

/// The first tag the authority tables hand out to regions created at run time.
pub const FIRST_DYNAMIC_TAG: u32 = 3;

/// The special-objects array: the image root (`Heap::image_root`), a plain pointer object of
/// [`special_objects::COUNT`] slots.
pub mod special_objects {
    /// `nil`.
    pub const NIL: usize = 0;
    /// `true`.
    pub const TRUE: usize = 1;
    /// `false`.
    pub const FALSE: usize = 2;
    /// The `Smalltalk` global: the `SystemDictionary` instance.
    pub const SMALLTALK: usize = 3;
    /// Array of class objects in class-table order (index = `ClassIndex`).
    pub const CLASS_TABLE: usize = 4;
    /// The symbol table ([`super::symbol_table`]).
    pub const SYMBOL_TABLE: usize = 5;
    /// The entry point: the compiled `DoIt` run after loading, or `nil`.
    pub const ENTRY_POINT: usize = 6;
    /// The globals table backing `Smalltalk` ([`super::globals_table`]).
    pub const GLOBALS: usize = 7;
    /// Array of the 14 special-selector Symbols in `mt_bytecode::SpecialSelector` index order,
    /// used for the ordinary-send fallback of `sendSpecial`.
    pub const SPECIAL_SELECTORS: usize = 8;
    /// Array of class objects at the positions of [`super::well_known_classes`].
    pub const WELL_KNOWN_CLASSES: usize = 9;
    /// Number of slots of the special-objects array.
    pub const COUNT: usize = 10;
}

/// Classes the interpreter must find without a name lookup, by position in the
/// [`special_objects::WELL_KNOWN_CLASSES`] array. [`well_known_classes::NAMES`] gives the corpus
/// class name for each position, so the builder fills the array by name.
pub mod well_known_classes {
    /// `Object`.
    pub const OBJECT: usize = 0;
    /// `UndefinedObject`.
    pub const UNDEFINED_OBJECT: usize = 1;
    /// `True`.
    pub const TRUE_CLASS: usize = 2;
    /// `False`.
    pub const FALSE_CLASS: usize = 3;
    /// `SmallInteger` (immediate).
    pub const SMALL_INTEGER: usize = 4;
    /// `LargeInteger`.
    pub const LARGE_INTEGER: usize = 5;
    /// `Float`.
    pub const FLOAT: usize = 6;
    /// `Fraction`.
    pub const FRACTION: usize = 7;
    /// `Character` (immediate).
    pub const CHARACTER: usize = 8;
    /// `String`.
    pub const STRING: usize = 9;
    /// `Symbol`.
    pub const SYMBOL: usize = 10;
    /// `ByteArray`.
    pub const BYTE_ARRAY: usize = 11;
    /// `Array`.
    pub const ARRAY: usize = 12;
    /// `BlockClosure`.
    pub const BLOCK_CLOSURE: usize = 13;
    /// `Context`.
    pub const CONTEXT: usize = 14;
    /// `CompiledMethod`.
    pub const COMPILED_METHOD: usize = 15;
    /// `CompiledBlock`.
    pub const COMPILED_BLOCK: usize = 16;
    /// `Process`.
    pub const PROCESS: usize = 17;
    /// `Message` (the argument of `doesNotUnderstand:`).
    pub const MESSAGE: usize = 18;
    /// `Metaclass`.
    pub const METACLASS: usize = 19;
    /// `Class`.
    pub const CLASS: usize = 20;
    /// `SafeCallable`.
    pub const SAFE_CALLABLE: usize = 21;
    /// `CaptureManifest`.
    pub const CAPTURE_MANIFEST: usize = 22;
    /// `ValueDescriptor`.
    pub const VALUE_DESCRIPTOR: usize = 23;
    /// `OwnedRegion`.
    pub const OWNED_REGION: usize = 24;
    /// `Exception`.
    pub const EXCEPTION: usize = 25;
    /// `MessageNotUnderstood`.
    pub const MESSAGE_NOT_UNDERSTOOD: usize = 26;
    /// `CannotReturn` (§5.4).
    pub const CANNOT_RETURN: usize = 27;
    /// `ZeroDivide`.
    pub const ZERO_DIVIDE: usize = 28;
    /// `OwnershipError` (§4.11.4).
    pub const OWNERSHIP_ERROR: usize = 29;
    /// `ImmutableError`.
    pub const IMMUTABLE_ERROR: usize = 30;
    /// `SubscriptOutOfBounds`.
    pub const SUBSCRIPT_OUT_OF_BOUNDS: usize = 31;
    /// `Future` (ADR-011 C.1; positions 32–49 are M2's, layout version 2).
    pub const FUTURE: usize = 32;
    /// `Task`.
    pub const TASK: usize = 33;
    /// `CancellationCapability`.
    pub const CANCELLATION_CAPABILITY: usize = 34;
    /// `Outcome`.
    pub const OUTCOME: usize = 35;
    /// `FailureDescription`.
    pub const FAILURE_DESCRIPTION: usize = 36;
    /// `CancellationDescription`.
    pub const CANCELLATION_DESCRIPTION: usize = 37;
    /// `SharedStorage`.
    pub const SHARED_STORAGE: usize = 38;
    /// `SharedReference`.
    pub const SHARED_REFERENCE: usize = 39;
    /// `SharedStorageControl`.
    pub const SHARED_STORAGE_CONTROL: usize = 40;
    /// `TransferUnit`.
    pub const TRANSFER_UNIT: usize = 41;
    /// `TransferResult`.
    pub const TRANSFER_RESULT: usize = 42;
    /// `TransferReceiver`.
    pub const TRANSFER_RECEIVER: usize = 43;
    /// `BoundaryViolation` (§7).
    pub const BOUNDARY_VIOLATION: usize = 44;
    /// `IndependentFailure` (§9.5, ADR-011 F.3).
    pub const INDEPENDENT_FAILURE: usize = 45;
    /// `ResourceExhausted` (§27.6).
    pub const RESOURCE_EXHAUSTED: usize = 46;
    /// `TransferStateError` (§4.18.4).
    pub const TRANSFER_STATE_ERROR: usize = 47;
    /// `AlreadyClaimed` (§4.19).
    pub const ALREADY_CLAIMED: usize = 48;
    /// `InvalidCapture` (§6.9.9).
    pub const INVALID_CAPTURE: usize = 49;
    /// `ExportProjection`: the established export-projection descriptor (ADR-016 §3; layout
    /// version 3).
    pub const EXPORT_PROJECTION: usize = 50;
    /// `ProjectedDescription`: the value the trusted encoder produces through a projection
    /// (ADR-016 §3; layout version 3).
    pub const PROJECTED_DESCRIPTION: usize = 51;
    /// `ActorReference` (ADR-017 A.1; positions 52–59 are M3's, layout version 3, after
    /// ADR-016's two): the shareable identity of an actor, a protocol object.
    pub const ACTOR_REFERENCE: usize = 52;
    /// `ActorControl`: the owner-bound control handle of an actor.
    pub const ACTOR_CONTROL: usize = 53;
    /// `ActorMessage`: an accepted message between acceptance and turn start (runtime only).
    pub const ACTOR_MESSAGE: usize = 54;
    /// `ActorFailureReport`: what an actor's reporter receives (§15.4).
    pub const ACTOR_FAILURE_REPORT: usize = 55;
    /// `MailboxFull` (Companion §3.2).
    pub const MAILBOX_FULL: usize = 56;
    /// `ActorUnavailable` (Companion §3.7, §15.8).
    pub const ACTOR_UNAVAILABLE: usize = 57;
    /// `ActorTerminated` (§15.5: a request whose turn termination prevented).
    pub const ACTOR_TERMINATED: usize = 58;
    /// `ActorSpec`: the value describing an actor to spawn.
    pub const ACTOR_SPEC: usize = 59;
    /// `TaskScope` (ADR-018 A.2, E; positions 60–72 are M4's, layout version 5, which also had a
    /// 73rd until version 6): the owner-bound
    /// handle of a task scope (§10, §8.11.2).
    pub const TASK_SCOPE: usize = 60;
    /// `ScopedResult`: the owner-bound result handle of one fork of a scope (§10.3).
    pub const SCOPED_RESULT: usize = 61;
    /// `ChildAuthority`: the holder-bound view of the leases a structured child was granted.
    pub const CHILD_AUTHORITY: usize = 62;
    /// `BorrowRequest`: the value describing a borrow (§4.15.1), read by position.
    pub const BORROW_REQUEST: usize = 63;
    /// `AllocationRequest`: the value describing an allocation lease (§4.21.2, §4.22.2).
    pub const ALLOCATION_REQUEST: usize = 64;
    /// `BorrowLease`: the holder-bound handle of an accepted borrow (§4.15–4.16, §7.5).
    pub const BORROW_LEASE: usize = 65;
    /// `AllocationLease`: the holder-bound handle of an accepted allocation lease (§4.21–4.23).
    pub const ALLOCATION_LEASE: usize = 66;
    /// `StructuredFailure`: the abstract aggregate failure of a structured operation (§27.6.6).
    pub const STRUCTURED_FAILURE: usize = 67;
    /// `ScopeFailure` (§10.5, §10.8), instantiated by the runtime at delivery.
    pub const SCOPE_FAILURE: usize = 68;
    /// `CollectionFailure` (§11.6), instantiated by the runtime at delivery.
    pub const COLLECTION_FAILURE: usize = 69;
    /// `ReductionFailure` (§12.7), instantiated by the runtime at delivery.
    pub const REDUCTION_FAILURE: usize = 70;
    /// `NoResult`: a scoped result observed after its child failed or was cancelled (§10.3).
    pub const NO_RESULT: usize = 71;
    /// `ScopeStateError`: a control operation on a scope in the wrong state (§10.9).
    pub const SCOPE_STATE_ERROR: usize = 72;
    /// `TransactionFailure` (ADR-019 A.2, L.6; §19.8, §19.11.11; positions 73–75 are M5's, layout
    /// version 7): the standardized failure of a transaction abort whose information is not
    /// reconstructed typed, instantiated by the runtime at the abort boundary and reserved at an
    /// attempt's entry ([`super::transaction_failure`]).
    pub const TRANSACTION_FAILURE: usize = 73;
    /// `AccessSuspended` (ADR-019 I.1; §4.11.3–4.11.4, §4.15.6): an `OwnershipError` for authority
    /// present but suspended by a live ordinary grant, signalled by the runtime.
    pub const ACCESS_SUSPENDED: usize = 74;
    /// `SharedRegion` (ADR-019 J.1; §4.14.5): the boundary-shareable capability to allocate into a
    /// shared region of ordinary objects ([`super::shared_region`]).
    pub const SHARED_REGION: usize = 75;
    /// `LiteralArray` (ADR-042 B; §1.11): the value class of array literals, the privileged
    /// `#literalArray` domain's one member; layout version 14. Named only through this constant.
    pub const LITERAL_ARRAY: usize = 76;
    /// `OfferDescription` (ADR-041 H.1; §19.12.3; positions 77–79 are the restart offers', layout
    /// version 14): what a boundary tells of the restarts on offer ([`super::offer_description`]).
    /// Named only through this constant, as the next two are.
    pub const OFFER_DESCRIPTION: usize = 77;
    /// `LiveOffer` (ADR-041 J.5; §19.12.9): the supervising process's handle of a pending offer
    /// ([`super::live_offer`]).
    pub const LIVE_OFFER: usize = 78;
    /// `AnswerPlan` (ADR-041 F; §19.12.6): answers decided in advance ([`super::answer_plan`]).
    pub const ANSWER_PLAN: usize = 79;
    /// `RemoteObject` (ADR-T01 B.1, the decision T10; positions 80–81 came with
    /// layout version 15): the third root under `Object`, abstract — `basicNew` refuses it — and
    /// the class a stand-in's class must inherit from (`standInNew`).
    pub const REMOTE_OBJECT: usize = 80;
    /// `RemoteStandIn` (ADR-T01 D.2–D.3): the stand-ins' protocol, whose own method dictionary a
    /// send to a receiver with H0's `REMOTE` bit looks its selector up in, without a superclass
    /// walk (`mt_interp`'s `send_at`). Abstract and never instantiated.
    pub const REMOTE_STAND_IN: usize = 81;
    /// `VariableEnvironment` ([`super::environment`]; position 82 came with layout version 18).
    pub const VARIABLE_ENVIRONMENT: usize = 82;
    /// Number of well-known classes.
    pub const COUNT: usize = 83;

    /// Corpus class name at each position.
    pub const NAMES: [&str; COUNT] = [
        "Object",
        "UndefinedObject",
        "True",
        "False",
        "SmallInteger",
        "LargeInteger",
        "Float",
        "Fraction",
        "Character",
        "String",
        "Symbol",
        "ByteArray",
        "Array",
        "BlockClosure",
        "Context",
        "CompiledMethod",
        "CompiledBlock",
        "Process",
        "Message",
        "Metaclass",
        "Class",
        "SafeCallable",
        "CaptureManifest",
        "ValueDescriptor",
        "OwnedRegion",
        "Exception",
        "MessageNotUnderstood",
        "CannotReturn",
        "ZeroDivide",
        "OwnershipError",
        "ImmutableError",
        "SubscriptOutOfBounds",
        "Future",
        "Task",
        "CancellationCapability",
        "Outcome",
        "FailureDescription",
        "CancellationDescription",
        "SharedStorage",
        "SharedReference",
        "SharedStorageControl",
        "TransferUnit",
        "TransferResult",
        "TransferReceiver",
        "BoundaryViolation",
        "IndependentFailure",
        "ResourceExhausted",
        "TransferStateError",
        "AlreadyClaimed",
        "InvalidCapture",
        "ExportProjection",
        "ProjectedDescription",
        "ActorReference",
        "ActorControl",
        "ActorMessage",
        "ActorFailureReport",
        "MailboxFull",
        "ActorUnavailable",
        "ActorTerminated",
        "ActorSpec",
        "TaskScope",
        "ScopedResult",
        "ChildAuthority",
        "BorrowRequest",
        "AllocationRequest",
        "BorrowLease",
        "AllocationLease",
        "StructuredFailure",
        "ScopeFailure",
        "CollectionFailure",
        "ReductionFailure",
        "NoResult",
        "ScopeStateError",
        "TransactionFailure",
        "AccessSuspended",
        "SharedRegion",
        "LiteralArray",
        "OfferDescription",
        "LiveOffer",
        "AnswerPlan",
        "RemoteObject",
        "RemoteStandIn",
        "VariableEnvironment",
    ];
}

/// A class object (an instance of its metaclass) and a metaclass object (an instance of
/// `Metaclass`) share this layout. Runtime-protected; the corpus reaches the slots through the
/// `Behavior` primitives.
pub mod class_object {
    use crate::Format;

    /// Superclass object, or `nil` for `Object`.
    pub const SUPERCLASS: usize = 0;
    /// The [`super::method_dictionary`] object.
    pub const METHOD_DICTIONARY: usize = 1;
    /// SmallInteger encoding the instance format, see [`encode`] / [`decode`].
    pub const FORMAT: usize = 2;
    /// Symbol naming the class; `nil` for a metaclass (derive from [`THIS_CLASS`]).
    pub const NAME: usize = 3;
    /// Array of Symbols: the slots this class adds (not the inherited ones), in layout order.
    pub const INSTANCE_VARIABLE_NAMES: usize = 4;
    /// Array of [`super::global_binding`] objects for the class variables, or `nil`. For a
    /// metaclass object the slot holds the class side's declarations record instead (see
    /// [`CLASS_SIDE_DECLARATIONS`]): class variables belong to the class.
    pub const CLASS_VARIABLES: usize = 5;
    /// For a **metaclass** object, slot [`CLASS_VARIABLES`] holds the **class-side
    /// declarations** of its sole instance (ADR-014; ADR-021 F.1, runtime layout version 8): an
    /// Array of `{ name. form }` pairs, possibly empty — one read-only two-slot Array per class
    /// variable or class-side instance variable the class declares with a form, its name Symbol
    /// first and its form Symbol second: `#var` (ADR-014 §2; every class-side variable under the
    /// package policy `#classVariables : #classic`), and `#local`, `#dynamic` or `#once` for the
    /// forms of §4.9.1 once WS-B7.1 lowers them (a form's initialisation rule lives in the
    /// facility the binding holds, not here). A binding with no entry is a constant. Until
    /// layout version 7 the record was an Array of the bare `var` Symbols. The Array carries the
    /// class side's **sealed state** in its H1 tag: runtime-protected (tag 0) until the class
    /// side is sealed, read-only (tag 1) afterwards — sealing retags it together with every
    /// class-variable binding not declared `var`, and the interpreter's class-side store path
    /// refuses a store into a class-side instance variable that is not declared `var` once it is
    /// read-only. `nil` means no declarations and an unsealed class side (a metaclass built by
    /// hand, or by an image of runtime layout version 2 before ADR-014). No slot index, object
    /// size or header bit changed: H0 bits 6–7 stay reserved for the transaction and Level 0
    /// barriers (ADR-001).
    pub const CLASS_SIDE_DECLARATIONS: usize = CLASS_VARIABLES;
    /// The form Symbol of a `var` entry of the declarations record (ADR-014 §2; ADR-021 F.1):
    /// a mutable class-side binding, a shared cell that sealing leaves alone. The forms
    /// `local`, `dynamic` and `once` of §4.9.1 join it with WS-B7.1's lowering.
    pub const FORM_VAR: &str = "var";

    /// Whether a class variable of one class and a class-side instance variable of another, above
    /// or below it, may have the same name (§28.3, ADR-014): the one rule for the image builder, a
    /// definition at run time and a class variable added in place. Each `facility` says whether the
    /// form is `local`, `dynamic` or `once`.
    ///
    /// On a class side the name means the slot, and the compiler goes by the class variable's form. So
    /// the two forms have to agree on whether a facility stands behind the name. With the class
    /// variable in the class below, neither may have one: the code that its header's rule makes takes
    /// the two for one, and the class variable gets the rule of the slot.
    pub const fn class_side_names_agree(
        variable_facility: bool,
        slot_facility: bool,
        variable_above: bool,
    ) -> bool {
        if variable_above {
            variable_facility == slot_facility
        } else {
            !variable_facility && !slot_facility
        }
    }
    /// Symbol: the category, or `nil`.
    pub const CATEGORY: usize = 6;
    /// String: the class comment, or `nil`.
    pub const COMMENT: usize = 7;
    /// For a metaclass: its sole instance (the class object). For a class: `nil`.
    pub const THIS_CLASS: usize = 8;
    /// SmallInteger: the `ClassIndex` carried in the header of this class's instances.
    pub const CLASS_INDEX: usize = 9;
    /// SmallInteger: [`KIND_IDENTITY`], [`KIND_VALUE`] or [`KIND_ABSTRACT`].
    pub const KIND: usize = 10;
    /// The `ValueDescriptor` object of a concrete value class; the `ExceptionEscapeSchema` of an
    /// exception class that established one (§19.11.2); for an abstract value class with a
    /// constrained field, its own or inherited, a read-only Array parallel to its instance layout,
    /// the constraint Symbol of each field or `nil` (ADR-004's amendment of 2026-12-25); else `nil`.
    /// A reader asks [`KIND`], or the class of what it finds.
    pub const DESCRIPTOR: usize = 11;
    /// Array of direct subclasses, or `nil`: the subclasses in link order, then, at run time, nil
    /// spare room that a publication fills under the world stop, doubling the Array when full
    /// (`mt_interp::subclasses`; slice WS-K81). An image's Arrays are exact: the lowering writes
    /// them so and `mt_boot::save_heap` trims them.
    pub const SUBCLASSES: usize = 12;
    /// Symbol: the package name.
    pub const PACKAGE: usize = 13;
    /// Symbol naming the privileged equality domain (`#numeric`, `#text`, ...), or `nil`.
    pub const DOMAIN: usize = 14;
    /// The class's own established export projection (ADR-016 §3): an `ExportProjection`
    /// descriptor ([`super::export_projection`]) lowered from the class header's
    /// `#exportProjection`, or the built-in one of a kernel collection or stream, or `nil`.
    /// Never inherited in the slot: the encoder looks along the superclass chain and marks a
    /// description through a superclass's projection `#inherited`. A metaclass holds `nil`.
    /// Runtime layout version 3; a class object of an older image has no such slot.
    pub const EXPORT_PROJECTION: usize = 15;
    /// Number of slots of a class object.
    pub const SLOT_COUNT: usize = 16;

    /// Identity class.
    pub const KIND_IDENTITY: i64 = 0;
    /// Concrete value class.
    pub const KIND_VALUE: i64 = 1;
    /// Abstract value class (no instances).
    pub const KIND_ABSTRACT: i64 = 2;

    /// Encode the instance format for the [`FORMAT`] slot: the `Format` kind in the low byte and
    /// the number of named slots above it.
    pub const fn encode(format: Format, named_slots: u32) -> i64 {
        ((named_slots as i64) << 8) | (format as u8 as i64)
    }

    /// Decode a [`FORMAT`] slot value; `None` for an unknown format byte.
    pub fn decode(value: i64) -> Option<(Format, u32)> {
        let format = Format::from_u8((value & 0xFF) as u8)?;
        Some((format, (value >> 8) as u32))
    }

    /// The direct subclasses a [`SUBCLASSES`] Array of `length` slots holds, `is_nil(i)` saying
    /// whether its slot `i` is `nil`: the index of the first `nil`, by binary search — the
    /// subclasses lead, every slot of the spare room after them is `nil` —, or `length` for an
    /// exact Array (slice WS-K81). The one count the runtime's appends (`mt_interp::subclasses`)
    /// and the save's trim (`mt_boot::trim_subclasses`) both read.
    pub fn subclass_count(length: usize, is_nil: impl Fn(usize) -> bool) -> usize {
        let (mut low, mut high) = (0, length);
        while low < high {
            let middle = low + (high - low) / 2;
            if is_nil(middle) {
                high = middle;
            } else {
                low = middle + 1;
            }
        }
        low
    }
}

/// The method dictionary of a class or metaclass, hashed by the selectors since image format 2 and
/// layout version 12 (ADR-039 B, option 2; slice WS-M1): two parallel Arrays of `2^k` slots,
/// `k ≥ 2`. A selector lies at the first slot that was free for it from its home slot
/// `h & (2^k − 1)` on, cyclically, `h` its identity hash (a Symbol's semantic hash, in its `H1`);
/// a free slot is `nil` in both. No slot index follows the order of installation.
/// `mt_heap::method_dictionary` is the one module that finds, adds, removes and validates entries,
/// and has the load factor. Until layout version 11 the entries were the arrays' first `SIZE`
/// slots, in installation order.
pub mod method_dictionary {
    /// Array of selector Symbols, each at its hashed slot; every other slot is `nil`.
    pub const SELECTORS: usize = 0;
    /// Array of `CompiledMethod` objects parallel to [`SELECTORS`]; `nil` where it is.
    pub const METHODS: usize = 1;
    /// SmallInteger: number of entries, wherever they lie.
    pub const SIZE: usize = 2;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 3;
}

/// A global or class-variable binding: the cell that `pushGlobal` / `storeGlobal` address
/// through a binding literal. Its H1 tag is its sealed state (ADR-014): `IMAGE_SHARED_TAG`
/// while it is a mutable shared cell (a `var` class variable, any binding during the boot
/// phase), tag 1 (read-only) once sealed — the access barrier then refuses every ordinary and
/// reflective store with `ImmutableError`, reads stay plain loads, and only code modification
/// (`Smalltalk at:put:`, §28.3) rebinds it.
///
/// Since layout version 7 (ADR-019 A.2, D.1, D.7) every binding carries
/// [`OREC`](global_binding::OREC), the orec of its `VALUE`: a `var` binding is a shared location
/// of region 0 whose ordinary and transactional accesses run the versioned protocol over this
/// inline orec (§3.3–3.4, §16.3; since WS-T2.2) — the fallback of D.1 that the
/// stripe measurement WS-T2.0 took. A sealed binding is immutable and untracked: its orec stays
/// `Unlocked(0)` and is never read.
pub mod global_binding {
    /// Symbol: the variable name.
    pub const KEY: usize = 0;
    /// The current value.
    pub const VALUE: usize = 1;
    /// SmallInteger: the orec of [`VALUE`] in the encoding of `mt_authority::shared::Orec` (two
    /// state bits, a 60-bit payload; [`super::shared_storage_object::OREC_STATE_BITS`]) —
    /// [`OREC_UNLOCKED_ZERO`], `Unlocked(0)`, when the binding is created, by the image builder
    /// as by `Smalltalk at:put:`. An immediate, never a reference, so the collector ignores it.
    pub const OREC: usize = 2;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 3;
    /// The SmallInteger of [`OREC`] in a fresh binding: `Unlocked(0)`, state
    /// [`super::shared_storage_object::OREC_UNLOCKED`] with version 0.
    pub const OREC_UNLOCKED_ZERO: i64 = super::shared_storage_object::OREC_UNLOCKED;
}

/// The table behind `Smalltalk` (`SystemDictionary` has no instance variables).
pub mod globals_table {
    /// Array of Symbols; entries beyond [`SIZE`] are `nil`. The first [`SIZE`] are sorted by
    /// name in byte order — the image builder writes them so and the runtime inserts at the
    /// sorted place —, which the runtime's lookups rely on: a binary search (slice WS-K76). Each
    /// key is the interned Symbol of its name, one key a name (WS-K76's review). An invariant of
    /// the table's content, not of its layout.
    pub const KEYS: usize = 0;
    /// Array of [`super::global_binding`] objects parallel to [`KEYS`].
    pub const BINDINGS: usize = 1;
    /// SmallInteger: number of entries in use.
    pub const SIZE: usize = 2;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 3;
}

/// The symbol table: every interned Symbol exactly once, so that symbol identity is a word
/// comparison. Hashed since image format 2 (ADR-038 B; the administrator's decision D201; slice
/// WS-S1): `SYMBOLS` is an open-addressed table of 2^k slots, probed linearly from the Symbol's
/// semantic hash (§1.7.5) — its H1, which no collection, compaction, re-form or load changes —,
/// each slot `nil` (empty), [`TOMBSTONE`](symbol_table::TOMBSTONE) or a Symbol. Read and changed
/// through `mt_heap::symbols` alone, under the heap's symbol lock; weak on allocations (ADR-023
/// D.3): the collector leaves a tombstone for a Symbol nothing else reached.
pub mod symbol_table {
    /// Array of 2^k slots, k ≥ 3: `nil`, [`TOMBSTONE`] or a Symbol.
    pub const SYMBOLS: usize = 0;
    /// SmallInteger: the number of Symbols in the table.
    pub const SIZE: usize = 1;
    /// SmallInteger: the number of tombstones in the table. With [`SIZE`] at most half the slots.
    pub const TOMBSTONES: usize = 2;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 3;
    /// The value (a SmallInteger) of a slot whose Symbol a collection dropped: an immediate, so
    /// that no collection moves it and every reader tells it from a Symbol without a heap access.
    /// A lookup passes over it; an insertion may take its slot.
    pub const TOMBSTONE: i64 = 0;
}

/// The application-visible `Process` object (§5.2, §8.11.7): an identity object whose runtime
/// record lives in `mt-process`, keyed by [`process_object::PID`].
pub mod process_object {
    /// SmallInteger: the logical process id.
    pub const PID: usize = 0;
    /// String naming the process, or `nil`.
    pub const NAME: usize = 1;
    /// SmallInteger: the base priority band (0 low, 1 normal, 2 high; §6.6, ADR-011 A.1) the
    /// process was created with (a child's is its creator's, §6.2); `nil` until the scheduler
    /// records it. The band the process runs in now is the scheduler's (`Task >> priority:`
    /// changes it there, never in the child's own objects), and `Process >> priority` answers
    /// that one.
    pub const BAND: usize = 2;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 3;
}

/// The environment of an activation (`VariableEnvironment`): what the blocks made in it reach its arguments,
/// its temporaries and its receiver by, as long as one of them lives. Frames live on the process's logical
/// stack; a frame that makes a block, or of which somebody asks for the view ([`context`]), moves its variables
/// into the indexed part of this object, for good. The runtime's own: no program gets one (Foundation §28.1).
pub mod environment {
    /// The owning `Process` object.
    pub const PROCESS: usize = 0;
    /// The `CompiledMethod` or `CompiledBlock` being executed.
    pub const CODE: usize = 1;
    /// The defining (outer) environment of a block's activation, else `nil`.
    pub const OUTER: usize = 2;
    /// The home method's environment (non-local-return target); a method activation's own oop; `nil` for the
    /// body of a child or of a safe callable's invocation and the blocks made in it, whose home no
    /// return reaches (§6.8.8).
    pub const HOME: usize = 3;
    /// SmallInteger: the frame id in the process's logical stack.
    pub const FRAME_ID: usize = 4;
    /// SmallInteger: the generation stamp; a stale stamp means the frame has returned
    /// (`CannotReturn`, §5.4).
    pub const GENERATION: usize = 5;
    /// The receiver.
    pub const RECEIVER: usize = 6;
    /// The activation's [`context`](super::context), once somebody has asked for it, else `nil`: two questions about one
    /// activation answer the same object.
    pub const VIEW: usize = 7;
    /// Number of named slots; the indexed part holds `num_args + num_temps` slots.
    pub const NAMED_SLOTS: usize = 8;
}

/// A `Context`: the view of one activation that `thisContext` answers (Foundation §28.1). It tells which activation
/// it is and holds nothing of it, neither its variables nor its [`environment`]: whoever keeps one keeps nothing alive
/// that the activation held. What the activation holds is read through its frame, as long as that stands.
pub mod context {
    /// The owning `Process` object.
    pub const PROCESS: usize = 0;
    /// The `CompiledMethod` or `CompiledBlock` being executed.
    pub const CODE: usize = 1;
    /// SmallInteger: the program counter when the view was last asked for; 0 where the activation had ended before.
    pub const PC: usize = 2;
    /// SmallInteger: the frame id in the process's logical stack.
    pub const FRAME_ID: usize = 3;
    /// SmallInteger: the generation stamp, which no other activation of the process gets.
    pub const GENERATION: usize = 4;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 5;
}

/// A block closure: compiled code plus its defining context and receiver (ADR-005: closures
/// copy nothing; outer temporaries are reached through the context chain).
pub mod block_closure {
    /// The `CompiledBlock`.
    pub const COMPILED_BLOCK: usize = 0;
    /// The defining [`super::environment`].
    pub const OUTER_CONTEXT: usize = 1;
    /// The receiver (`self` of the home method).
    pub const RECEIVER: usize = 2;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 3;
}

/// A safe callable (§6.9): code plus an immutable capture template; no context, no receiver
/// authority.
pub mod safe_callable {
    /// The `CompiledBlock`.
    pub const COMPILED_BLOCK: usize = 0;
    /// Array: the validated capture template, one entry per manifest entry.
    pub const TEMPLATE: usize = 1;
    /// The admissible receiver, or `nil`.
    pub const RECEIVER: usize = 2;
    /// SmallInteger: the arity.
    pub const ARITY: usize = 3;
    /// Array of Symbols: the names of the captured bindings, in template order (§6.9.7).
    pub const CAPTURE_NAMES: usize = 4;
    /// The shared environment (slice WS-K91; ADR-011 D.1's amendment): the innermost of the
    /// read-only synthetic `Context`s built once from a template that holds immutable bindings
    /// only, which every invocation activates over; `nil` for every other callable, whose
    /// invocations each build a fresh environment from the template (§6.9.4). Appended without a
    /// layout-version change (ADR-005's amendment of WS-K91): a callable without the slot — a
    /// hand-built heap's, an image of an earlier binary's — reads as having none.
    pub const ENVIRONMENT: usize = 5;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 6;
}

/// `Exception` instances: the corpus `#instVars : [ 'messageText', 'signalContext', 'cause',
/// 'lapsedOffer' ]` (`corpus/Kernel-Exceptions/Exception.class.st`); the runtime reads them when it
/// reports an unhandled exception, records the signal context and encodes the cause chain
/// (ADR-011 F.2). All but the first are runtime-handled exception-control fields
/// ([`RUNTIME_HANDLED`](exception_object::RUNTIME_HANDLED), §19.11.1): escape schemas do not declare
/// them as payload and need not list them among their omissions.
pub mod exception_object {
    /// `messageText`: a String or `nil`.
    pub const MESSAGE_TEXT: usize = 0;
    /// `signalContext`: the `Context` of the activation that sent `signal`.
    pub const SIGNAL_CONTEXT: usize = 1;
    /// `cause`: the Exception the receiver was signalled because of (`signal:cause:`), or
    /// `nil`; the trusted encoder encodes the chain into [`super::failure_description::CAUSES`]
    /// under the schema's `causalLimit`.
    pub const CAUSE: usize = 2;
    /// `lapsedOffer`: in a reconstruction, what its description holds in
    /// [`super::failure_description::LAPSED_OFFER`] (§19.12.11), and in the cause of a `ScopeFailure`
    /// what the failure of the body had on offer (§10.8); `nil` in every other exception. Set by
    /// reconstruction (ADR-041 H.3) and by the exit of a scope whose body has failed (H.4).
    pub const LAPSED_OFFER: usize = 3;
    /// Number of slots of `Exception` itself; those of a subclass follow.
    pub const SLOT_COUNT: usize = 4;
    /// The names of the runtime-handled fields.
    pub const RUNTIME_HANDLED: [&str; 3] = ["signalContext", "cause", "lapsedOffer"];
}

/// `ExceptionEscapeSchema` instances (§19.11.2; `corpus/Kernel-Exceptions/ExceptionEscapeSchema.class.st`):
/// the corpus `#instVars : [ 'exceptionClass', 'tagName', 'version', 'delivery', 'fields',
/// 'omissions', 'causalLimit', 'resumption', 'summary' ]`, lowered from a class header's
/// `#escapeSchema` by the image builder (`mt_boot::ESCAPE_SCHEMA_SLOTS` names the same slots) into a read-only identity object
/// (tag [`crate::Tag::VALUE`]) held in [`class_object::DESCRIPTOR`]. The trusted encoder
/// (ADR-011 F.2) reads it by position.
pub mod exception_escape_schema {
    /// The exception class object the schema serves (exactly that class, not its subclasses).
    pub const EXCEPTION_CLASS: usize = 0;
    /// Symbol: the `#tag` of the header.
    pub const TAG_NAME: usize = 1;
    /// SmallInteger: the schema version.
    pub const VERSION: usize = 2;
    /// Symbol: `#typed` or `#descriptive`, or `nil`.
    pub const DELIVERY: usize = 3;
    /// Read-only Array of 2-slot read-only Arrays `[field Symbol, representation-kind Symbol]`
    /// in header order.
    pub const FIELDS: usize = 4;
    /// Read-only Array of 2-slot read-only Arrays `[omitted field Symbol, reconstruction
    /// default]` in header order.
    pub const OMISSIONS: usize = 5;
    /// SmallInteger: the causal limit, or `nil` (the encoder's default applies).
    pub const CAUSAL_LIMIT: usize = 6;
    /// Symbol: the representation kind of the value that the standard restart `#resume` takes when
    /// it is offered beyond the process (§19.11.2, §19.12.2), or `nil`: it is not offered.
    pub const RESUMPTION: usize = 7;
    /// Read-only Array of 2-slot read-only Arrays `[field Symbol, alternative Symbol]` in header
    /// order: what the summary of an offer carries for a field that it may not ([`SUMMARY_ALTERNATIVES`];
    /// §19.12.3).
    pub const SUMMARY: usize = 8;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 9;
    /// The alternatives a schema may declare for a field in a failure summary (ADR-041 H.2): `nil`
    /// in place of the value, or the type tag of the object, its class's name.
    pub const SUMMARY_ALTERNATIVES: [&str; 2] = ["absent", "typeTag"];
    /// The kinds a parameter of an offerable restart and the resumption value may have
    /// (§19.12.2; ADR-041 D): the vocabulary read in the answering direction.
    pub const ANSWER_KINDS: [&str; 7] = [
        "scalar",
        "immutableText",
        "immutableBytes",
        "completedValue",
        "admissibleReference",
        "optional",
        "boundedSequence",
    ];
    /// The representation kinds a schema field or a projection field may declare: the
    /// vocabulary of §19.11.4 and ADR-011 F.2, then `projection` (describe the object through
    /// its class's export projection) and `described` (an application describer when describers
    /// are enabled; ADR-016 §4 is not built, so it encodes exactly as `projection`).
    pub const REPRESENTATION_KINDS: [&str; 9] = [
        "scalar",
        "immutableText",
        "immutableBytes",
        "completedValue",
        "survivingReference",
        "optional",
        "boundedSequence",
        "projection",
        "described",
    ];
}

/// `ExportProjection` instances (ADR-016 §3; `corpus/Kernel-Exceptions/ExportProjection.class.st`):
/// the corpus `#instVars : [ 'projectedClass', 'version', 'fields', 'kernel', 'depthLimit',
/// 'nodeLimit', 'byteLimit', 'sequenceLimit' ]`. Established when the class is (the image
/// builder lowers a header's `#exportProjection` after validating it completely, and gives each
/// kernel collection and stream class its built-in one), read-only (tag
/// [`crate::Tag::VALUE`]), held in [`class_object::EXPORT_PROJECTION`]; its identity is the
/// projection's fresh nominal tag. The trusted encoder reads it by position.
pub mod export_projection {
    /// The class object that established the projection.
    pub const PROJECTED_CLASS: usize = 0;
    /// SmallInteger: the projection version (1).
    pub const VERSION: usize = 1;
    /// Read-only Array of 2-slot read-only Arrays `[field Symbol, representation-kind Symbol]`
    /// in header order; empty for a kernel projection.
    pub const FIELDS: usize = 2;
    /// Symbol naming the built-in extraction of a kernel projection ([`KERNEL_KINDS`]), or
    /// `nil` for a declared one.
    pub const KERNEL: usize = 3;
    /// SmallInteger: the declared `#depth` limit, or `nil` (the export's applies).
    pub const DEPTH_LIMIT: usize = 4;
    /// SmallInteger: the declared `#nodes` limit, or `nil`.
    pub const NODE_LIMIT: usize = 5;
    /// SmallInteger: the declared `#bytes` limit, or `nil`.
    pub const BYTE_LIMIT: usize = 6;
    /// SmallInteger: the declared `#sequenceLength` limit, or `nil`.
    pub const SEQUENCE_LIMIT: usize = 7;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 8;
    /// The built-in extractions of the kernel projections, by the layout they read: an indexed
    /// `Array`, an `OrderedCollection`, the elements of a hashed `Set`, the associations of a
    /// hashed `Dictionary`, the text of a `StringBuilder`, the bytes of a `ByteBuffer`, a
    /// positionable stream.
    pub const KERNEL_KINDS: [&str; 7] = [
        "indexed",
        "ordered",
        "set",
        "dictionary",
        "text",
        "bytes",
        "stream",
    ];
}

/// `ProjectedDescription` values (ADR-016 §3; `corpus/Kernel-Concurrency/ProjectedDescription.class.st`):
/// the corpus `#fields : [ #projection, #className, #fieldNames, #fieldValues, #marks,
/// #truncation ]` of a value class. The trusted encoder fills a fresh instance and completes it
/// through the value semantics: a description, never the described object (§19.5).
pub mod projected_description {
    /// The `ExportProjection` that produced the fields (its identity is the projection tag), or
    /// `nil` for a description that lists no fields.
    pub const PROJECTION: usize = 0;
    /// Symbol: the safe class name of the described object.
    pub const CLASS_NAME: usize = 1;
    /// Read-only Array of the described field names (Symbols), or `nil` for none.
    pub const FIELD_NAMES: usize = 2;
    /// Read-only Array of the encoded field values, parallel to [`FIELD_NAMES`], or `nil`.
    pub const FIELD_VALUES: usize = 3;
    /// SmallInteger: the marks as bits ([`MARK_TRUNCATED`] ...).
    pub const MARKS: usize = 4;
    /// Symbol: why the description was cut (`#depth`, `#nodes`, `#bytes`, `#sequenceLength`),
    /// or `nil`.
    pub const TRUNCATION: usize = 5;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 6;
    /// Mark `#truncated`: something was cut; [`TRUNCATION`] names the limit.
    pub const MARK_TRUNCATED: i64 = 1;
    /// Mark `#cycle`: a reference back to an object on the current path, not described again.
    pub const MARK_CYCLE: i64 = 2;
    /// Mark `#unreadable`: the failing execution may not read the object (§19.11.5).
    pub const MARK_UNREADABLE: i64 = 4;
    /// Mark `#noProjection`: the object's class (and its superclasses) declare none.
    pub const MARK_NO_PROJECTION: i64 = 8;
    /// Mark `#inherited`: described through a superclass's projection; the subclass's own
    /// additional fields were not read.
    pub const MARK_INHERITED: i64 = 16;
}

/// The body of a **stand-in** (ADR-T01 D.1; the decision T10; runtime layout version 15): an
/// object whose H0 has `REMOTE` (`crate::Header0::REMOTE`), its CLASS_INDEX the remote object's
/// own class, identity branch, format `Bytes` of [`stand_in::SIZE`] bytes and tag 1 (immutable
/// contents).
/// Byte offsets into the body; written once by the `standInNew` primitive, read by
/// `standInOid`, `standInTimeline` and the runtime's `==` (two stand-ins are identical when their
/// bodies are equal, D.4).
pub mod stand_in {
    /// The OID's first byte (TESSERA §1.1.1: 128 bits, the home's key in its first bytes).
    pub const OID: usize = 0;
    /// The OID's length in bytes.
    pub const OID_SIZE: usize = 16;
    /// The timeline's first byte: an unsigned 64-bit Integer, big-endian.
    pub const TIMELINE: usize = 16;
    /// The timeline's length in bytes.
    pub const TIMELINE_SIZE: usize = 8;
    /// The body's size in bytes.
    pub const SIZE: usize = 24;
    /// The bits of the OID's hash the identity hash keeps (TESSERA edition 18 R5.4, primitive 22's
    /// rule): the OID's last four bytes read as a big-endian unsigned Integer, modulo 2^30.
    pub const HASH_MASK: u32 = (1 << 30) - 1;

    /// The identity hash of a stand-in, and of the resident of its OID (ADR-T01 B.4): the OID's
    /// last four bytes as a big-endian unsigned Integer, modulo 2^30.
    pub const fn oid_hash(oid: &[u8; OID_SIZE]) -> u32 {
        u32::from_be_bytes([oid[12], oid[13], oid[14], oid[15]]) & HASH_MASK
    }
}

/// `Message` instances (`doesNotUnderstand:` argument): `#instVars : [ 'selector', 'arguments' ]`.
pub mod message_object {
    /// The selector Symbol.
    pub const SELECTOR: usize = 0;
    /// The Array of arguments.
    pub const ARGUMENTS: usize = 1;
    /// Number of named slots.
    pub const SLOT_COUNT: usize = 2;
}

/// The primitive declaration stored in `mt_bytecode::layout::method::PRIMITIVE`: a 4-slot
/// `Array`.
pub mod primitive_declaration {
    /// The primitive name Symbol.
    pub const NAME: usize = 0;
    /// The module Symbol, or `nil`.
    pub const MODULE: usize = 1;
    /// The effect-category Symbol (§30.1).
    pub const EFFECT: usize = 2;
    /// SmallInteger slot index of the `error:` temporary, or `nil`.
    pub const ERROR_VARIABLE: usize = 3;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 4;
}

/// One entry of `mt_bytecode::layout::method::PRAGMAS`: a 2-slot `Array`.
pub mod pragma_object {
    /// The pragma selector Symbol.
    pub const SELECTOR: usize = 0;
    /// The Array of literal arguments.
    pub const ARGUMENTS: usize = 1;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 2;
}

/// `OwnedRegion` instances: `#instVars : [ 'descriptor', 'control' ]`.
pub mod owned_region_object {
    /// The `RegionDescriptor`.
    pub const DESCRIPTOR: usize = 0;
    /// The `RegionControl`.
    pub const CONTROL: usize = 1;
}

/// `RegionDescriptor` instances: `#instVars : [ 'regionId' ]`.
pub mod region_descriptor_object {
    /// SmallInteger: the region id.
    pub const REGION_ID: usize = 0;
}

/// `RegionControl` instances have no instance variables; the runtime gives them two
/// runtime-protected indexed slots (tag [`crate::Tag::RUNTIME`], so Smalltalk never reads them).
pub mod region_control_object {
    /// SmallInteger: the region id.
    pub const REGION_ID: usize = 0;
    /// The `RegionDescriptor` of the region.
    pub const DESCRIPTOR: usize = 1;
    /// Array of the region's registered `FootprintDescriptor`s in registration order, or `nil`.
    pub const FOOTPRINTS: usize = 2;
    /// SmallInteger: number of registrations in use in [`FOOTPRINTS`].
    pub const FOOTPRINT_COUNT: usize = 3;
    /// Number of indexed slots.
    pub const SLOT_COUNT: usize = 4;
}

/// `Association` values: fields `key` and `value`.
pub mod association_object {
    /// The key.
    pub const KEY: usize = 0;
    /// The value.
    pub const VALUE: usize = 1;
    /// Number of fields.
    pub const SLOT_COUNT: usize = 2;
}

/// The capture template of a `SafeCallable` ([`safe_callable::TEMPLATE`]): a flat `Array` of
/// `(scope level, slot index, value)` triples, one per captured outer binding; a fresh
/// environment is built from it on every invocation (§6.9.4), or once, at construction, for a
/// template of immutable bindings only ([`safe_callable::ENVIRONMENT`]; slice WS-K91).
pub mod safe_callable_template {
    /// Entries per captured binding.
    pub const STRIDE: usize = 3;
}

/// `FootprintDescriptor` instances (§4.13): the corpus `#instVars : [ 'kind', 'region', 'target',
/// 'first', 'length', 'parts' ]` plus two hidden indexed slots, the runtime footprint id and,
/// since layout version 5 (ADR-018 A.2, C.7), the issuing allocation lease of a temporary
/// footprint. Read-only identity objects (tag 1) once filled.
pub mod footprint_descriptor_object {
    /// Symbol: `#range`, `#subregion` or `#union`.
    pub const KIND: usize = 0;
    /// The `RegionDescriptor` of the owning region.
    pub const REGION: usize = 1;
    /// The object of a temporary footprint (§4.23), which crosses no boundary with it; `nil` in every
    /// other descriptor: what a registration covers is in [`COVERED`].
    pub const TARGET: usize = 2;
    /// SmallInteger: 1-based first index of a range, else `nil`.
    pub const FIRST: usize = 3;
    /// SmallInteger: length of a range, else `nil`.
    pub const LENGTH: usize = 4;
    /// A union's parts: a read-only Array of their descriptors; else `nil`.
    pub const PARTS: usize = 5;
    /// Number of named slots.
    pub const NAMED_SLOTS: usize = 6;
    /// Indexed slot 0 (absolute slot 6): SmallInteger runtime `FootprintId`.
    pub const FOOTPRINT_ID: usize = 6;
    /// Indexed slot 1 (absolute slot 7; layout version 5, ADR-018 A.2): the packed `LeaseIdx` of
    /// the allocation lease that issued a temporary footprint (§4.23, C.7), or `nil` for a
    /// registration. A packed index rather than the `AllocationLease` handle, which is
    /// holder-bound (§7.5): the descriptor stays a read-only identity object that grants nothing
    /// and crosses boundaries (§4.11.2). Every descriptor before WS-A8 holds `nil`.
    pub const LEASE: usize = 7;
    /// Indexed slot 2 (absolute slot 8; layout version 16): what the footprint covers, as long as it
    /// is registered: the indexed object of a range, an Array of the members of a subregion, the
    /// [`super::shared_storage_object`] of a shared storage's footprint or of a range of it; `nil`
    /// for a whole region, a union and a temporary footprint. No boundary asks for it, since a
    /// descriptor grants nothing (§4.11.2, §7.5), so no program reads it: `basicAt:` refuses the
    /// slot and `basicSize` does not count it ([`READABLE_SLOTS`]); `target` and `parts` answer from
    /// it whoever may reach what it names. The runtime sets it to `nil` when the registration ends
    /// and when its owner has ended, so that a descriptor somebody keeps holds nothing (§4.12.4).
    pub const COVERED: usize = 8;
    /// How many slots reflection shows: the named ones and the first two hidden ones.
    pub const READABLE_SLOTS: usize = 8;
    /// Number of slots the runtime gives a descriptor: the named ones and the three hidden ones.
    pub const SLOT_COUNT: usize = 9;
}

/// `StringBuilder` instances: `#instVars : [ 'buffer', 'byteCount', 'characterCount' ]`.
pub mod string_builder_object {
    /// The `ByteBuffer` holding UTF-8; replaced by a larger one when full.
    pub const BUFFER: usize = 0;
    /// SmallInteger: bytes used.
    pub const BYTE_COUNT: usize = 1;
    /// SmallInteger: characters appended.
    pub const CHARACTER_COUNT: usize = 2;
}

/// `CaptureManifest` instances: `#instVars : [ 'immutableBindings', 'mutableCells',
/// 'referencesSelf', 'homeDescriptor', 'nestedDependencies', 'hasNonLocalReturn' ]` (§6.8.3),
/// lowered by the image builder and read by the interpreter and `safeCallableCreate`.
pub mod capture_manifest_object {
    /// Array of [`super::manifest_entry`] triples for immutable bindings.
    pub const IMMUTABLE_BINDINGS: usize = 0;
    /// Array of [`super::manifest_entry`] triples for mutable cells.
    pub const MUTABLE_CELLS: usize = 1;
    /// Boolean: the block or a nested block uses `self`, `super` or an instance variable.
    pub const REFERENCES_SELF: usize = 2;
    /// Array `[class name Symbol, selector Symbol, depth SmallInteger, hasNonLocalReturn Boolean]`.
    pub const HOME_DESCRIPTOR: usize = 3;
    /// Array of the manifests of directly nested blocks.
    pub const NESTED_DEPENDENCIES: usize = 4;
    /// Boolean: a lexical non-local return exists in the block or a nested block.
    pub const HAS_NON_LOCAL_RETURN: usize = 5;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 6;
}

/// One manifest entry: a 3-slot `Array`.
pub mod manifest_entry {
    /// Symbol: the binding name.
    pub const NAME: usize = 0;
    /// SmallInteger: scope level (1 = the defining context).
    pub const LEVEL: usize = 1;
    /// SmallInteger: slot index within that scope.
    pub const INDEX: usize = 2;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 3;
}

/// Representations of the privileged value classes that the corpus declares without fields.
pub mod value_representation {
    /// `Float`: `Format::Words`, one word holding the IEEE 754 binary64 bits.
    pub const FLOAT_WORDS: usize = 1;
    /// `LargeInteger`: `Format::Bytes`, two's complement, little-endian, minimal length (no
    /// redundant sign bytes), never holding a value that fits a SmallInteger.
    pub const LARGE_INTEGER_FORMAT: super::Format = super::Format::Bytes;
    /// `String` and `Symbol`: `Format::Bytes` holding UTF-8; `ByteArray`: `Format::Bytes`.
    pub const TEXT_FORMAT: super::Format = super::Format::Bytes;
}

/// A `Future` (ADR-011 C.2; §8.11.3, §9): the observation handle of an independent child.
/// Runtime-protected; the corpus declares no instance variables and reaches the slots through
/// the `future*` primitives. While the child is pending, [`future_object::CHILD`] indexes its
/// ledger record; settlement copies the terminal outcome into [`future_object::STATE`],
/// [`future_object::OUTCOME`] and [`future_object::ORIGIN`] and frees the record,
/// so a settled handle needs no record and settlement allocates nothing (§27.6.8). A `Future`
/// passes every boundary (ADR-011 C.5: a protocol object, repeatedly shareable).
pub mod future_object {
    /// SmallInteger: the packed `ChildIdx` of the pending child's record (`mt_core::ChildIdx`),
    /// or `nil` once terminal.
    pub const CHILD: usize = 0;
    /// Symbol: `#pending`, `#completed`, `#failed` or `#cancelled`.
    pub const STATE: usize = 1;
    /// The result oop (completed), a `FailureDescription` or a SmallInteger-encoded minimal
    /// failure (failed), or a `CancellationDescription` or a SmallInteger-encoded minimal record
    /// (cancelled); `nil` while pending.
    pub const OUTCOME: usize = 2;
    /// SmallInteger: the pid where the packed minimal record in [`OUTCOME`] arose, or `nil` when
    /// the outcome is no packed record (layout version 5, ADR-018 A.1). The packed SmallInteger
    /// of §27.6.4 keeps category, reason and flags only (24 bits), so settlement writes the
    /// origin here with the outcome, before the state's release store, without allocating, and
    /// the first observation's materialisation reads it.
    pub const ORIGIN: usize = 3;
    /// Symbol: `#future` or `#task`, the handle kind the child was created with (slot 3 before
    /// layout version 5).
    pub const KIND: usize = 4;
    /// SmallInteger: the pid of the process that supervises the producer (§19.12.8; ADR-041 I;
    /// layout version 14), or `nil` for an unsupervised one. Written at creation and never changed:
    /// waiting for an offer is refused to every other caller before observation (§19.12.9), also
    /// when the producer has settled and its record is gone.
    pub const SUPERVISOR: usize = 5;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 6;
}

/// A `TaskScope` (ADR-018 A.2, E; §10, §8.11.2): the owner-bound handle of one task scope.
/// Runtime-protected (the corpus declares no instance variables); every control operation checks
/// [`task_scope::OWNER`] against the active process before inspecting anything (§10.9,
/// F-34.3-076), and a boundary rejects it. While the scope's record lives,
/// [`task_scope::SCOPE`] indexes it; at exit the recorded outcome is copied here, so repeated
/// joins and owner inspection read the handle alone (§10.7, §10.9).
pub mod task_scope {
    /// SmallInteger: the packed `ScopeIdx` of the scope's ledger record, or `nil` after exit.
    pub const SCOPE: usize = 0;
    /// SmallInteger: the pid of the owner.
    pub const OWNER: usize = 1;
    /// Symbol: `#open`, `#settling`, `#settled` or `#exited`.
    pub const STATE: usize = 2;
    /// Symbol: the recorded child settlement outcome `#successful`, `#failed`, `#cancelled` or
    /// `#cancelledByOwner` (§10.5), written at the scope's exit; `nil` until then.
    pub const RECORDED: usize = 3;
    /// The recorded failure Array, kept for repeated joins (F-34.3-074), or `nil`.
    pub const FAILURES: usize = 4;
    /// Boolean: whether the recorded outcome has been delivered (§10.8, F-34.3-073).
    pub const DELIVERED: usize = 5;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 6;
}

/// A `ScopedResult` (ADR-018 A.2, E.7; §10.3): the owner-bound result handle of one fork. Its
/// first four slots are those of a [`future_object`], so the settlement's publication
/// (`Interpreter::publish_outcome`) serves both; runtime-protected, owner only.
pub mod scoped_result {
    /// SmallInteger: the packed `ChildIdx` of the pending fork's record, or `nil` once terminal.
    pub const CHILD: usize = 0;
    /// Symbol: `#pending`, `#completed`, `#failed` or `#cancelled`.
    pub const STATE: usize = 1;
    /// The result, a `FailureDescription`, a `CancellationDescription` or a SmallInteger-encoded
    /// minimal record; `nil` while pending.
    pub const OUTCOME: usize = 2;
    /// SmallInteger: the origin pid of a packed minimal record in [`OUTCOME`], or `nil`.
    pub const ORIGIN: usize = 3;
    /// The [`super::task_scope`] the fork belongs to.
    pub const SCOPE: usize = 4;
    /// SmallInteger: the fork's position in its scope (aggregation order, §27.6.6).
    pub const POSITION: usize = 5;
    /// SmallInteger: the pid of the scope's owner.
    pub const OWNER: usize = 6;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 7;
}

/// A `ChildAuthority` (ADR-018 A.2, E.1, F.1): the holder-bound view a structured child (a fork
/// or a callback invocation) has of the leases its plan granted it, answered as its block's
/// optional argument. Runtime-protected; a boundary rejects it.
pub mod child_authority {
    /// SmallInteger: the pid of the holder.
    pub const HOLDER: usize = 0;
    /// Array of [`super::borrow_lease`] handles in request order, or `nil`.
    pub const BORROWS: usize = 1;
    /// Array of [`super::allocation_lease`] handles in request order, or `nil`.
    pub const ALLOCATIONS: usize = 2;
    /// Array of the allocation names (Symbols), parallel to [`ALLOCATIONS`], or `nil`.
    pub const NAMES: usize = 3;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 4;
}

/// A `BorrowLease` (ADR-018 A.2, B.2, B.6; §4.15–4.16): the holder-bound handle of an accepted
/// exclusive or read-only borrow. Runtime-protected; usable only by its designated execution
/// (§7.5), so a boundary rejects it.
pub mod borrow_lease {
    /// SmallInteger: the packed `LeaseIdx` (`mt_core::LeaseIdx`), or `nil` once returned.
    pub const LEASE: usize = 0;
    /// SmallInteger: the pid of the holder.
    pub const HOLDER: usize = 1;
    /// The `FootprintDescriptor` the lease covers.
    pub const FOOTPRINT: usize = 2;
    /// Symbol: `#exclusive` or `#readOnly`.
    pub const MODE: usize = 3;
    /// Symbol: `#active` or `#returned`.
    pub const STATE: usize = 4;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 5;
}

/// An `AllocationLease` (ADR-018 A.2, C; §4.21–4.23): the holder-bound handle of an accepted
/// allocation lease, or of a structured child's default allocation lease (ADR-018 A9.4: `KIND`
/// `#default`, `LEASE` nil, the lease known by its holder). Runtime-protected; a boundary rejects
/// it (§7.5).
pub mod allocation_lease {
    /// SmallInteger: the packed `LeaseIdx`, or `nil` once returned and for a default lease.
    pub const LEASE: usize = 0;
    /// SmallInteger: the pid of the holder.
    pub const HOLDER: usize = 1;
    /// The `RegionDescriptor` of the destination region.
    pub const DESTINATION: usize = 2;
    /// Symbol: the name the plan gave the lease.
    pub const NAME: usize = 3;
    /// Symbol: `#explicit`, `#nondelegable` or `#default` (ADR-018 A9.3–A9.4; §4.22.2).
    pub const KIND: usize = 4;
    /// Symbol: `#active` or `#returned`.
    pub const STATE: usize = 5;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 6;
}

/// `BorrowRequest` values (ADR-018 A.2, B.1; §4.15.1): the corpus `#fields : [ #mode,
/// #footprint, #delegation, #assignment, #key ]` of a value class whose fields the plan resolver
/// reads by position, as it reads a `CapturePlan`'s. Descriptive only (§7.5): creating one grants
/// nothing. The fifth field (WS-A6) is the derived equality key, which the resolver does not
/// read: the descriptor itself, or the footprints of an `exclusiveEach:` as a chain of
/// `Association` values, so that equal requests are equal although the Array of an
/// `exclusiveEach:` is an identity object.
pub mod borrow_request {
    /// Symbol: `#exclusive` or `#readOnly`.
    pub const MODE: usize = 0;
    /// The `FootprintDescriptor`, or for `exclusiveEach:` an Array of them.
    pub const FOOTPRINT: usize = 1;
    /// Symbol: `#none`, `#readOnly` or `#partition` (§4.15.2).
    pub const DELEGATION: usize = 2;
    /// Symbol: `#single`, `#each` or `#sequential` (ADR-018 B.7).
    pub const ASSIGNMENT: usize = 3;
    /// The derived equality key (the descriptor, or a chain of Associations over the footprints
    /// of an `exclusiveEach:`).
    pub const KEY: usize = 4;
    /// Number of fields.
    pub const SLOT_COUNT: usize = 5;
}

/// `AllocationRequest` values (ADR-018 A.2, B.1, A9.2–A9.3; §4.21.2, §4.22.2–4.22.3): the corpus
/// `#fields : [ #destination, #name, #mode, #quota, #source ]`, read by position by the plan
/// resolver.
pub mod allocation_request {
    /// The destination's `RegionDescriptor`, or `nil` for a `fromLease:` request and for
    /// `private`.
    pub const DESTINATION: usize = 0;
    /// Symbol: the lease's name in the plan, or `nil` for `private`.
    pub const NAME: usize = 1;
    /// `nil` for an ordinary (delegable) lease, `#nondelegable` (§4.22.2), or `#private` for the
    /// plan element that gives the operation's children private allocation (§4.21.2).
    pub const MODE: usize = 2;
    /// SmallInteger: the quota in words of fresh storage (C.6), or `nil` for none.
    pub const QUOTA: usize = 3;
    /// The source `AllocationLease` of a `fromLease:` request, or `nil`.
    pub const SOURCE: usize = 4;
    /// Number of fields.
    pub const SLOT_COUNT: usize = 5;
}

/// `StructuredFailure` instances (ADR-018 A.2, D.5; §27.6.4–27.6.6) and its subclasses
/// `ScopeFailure`, `CollectionFailure` and `ReductionFailure`: the [`exception_object`] prefix,
/// then the aggregate the runtime fills at delivery (Reporting class, row 7 of §27.6.10).
pub mod structured_failure {
    /// `messageText` (the [`super::exception_object`] prefix).
    pub const MESSAGE_TEXT: usize = super::exception_object::MESSAGE_TEXT;
    /// `signalContext`.
    pub const SIGNAL_CONTEXT: usize = super::exception_object::SIGNAL_CONTEXT;
    /// `cause`: the body's error of a scope failure at exit (§10.8), or `nil`.
    pub const CAUSE: usize = super::exception_object::CAUSE;
    /// `lapsedOffer`.
    pub const LAPSED_OFFER: usize = super::exception_object::LAPSED_OFFER;
    /// Symbol: the operation kind (`#scope`, `#collect`, `#do`, `#collectTransfer`,
    /// `#fixedTree`, `#associative`).
    pub const KIND: usize = 4;
    /// Array of the retained child failures (`FailureDescription`s or packed minimal records),
    /// ordered by position, at most K = 16 (§27.6.6), or `nil`.
    pub const FAILURES: usize = 5;
    /// Array of SmallIntegers parallel to [`FAILURES`]: each failure's position, or `nil`.
    pub const POSITIONS: usize = 6;
    /// Array of the operation-level failures, kept apart from child failures (Companion §4.5),
    /// or `nil`.
    pub const OPERATION_FAILURES: usize = 7;
    /// SmallInteger: the child failures beyond K that were not retained.
    pub const OMITTED: usize = 8;
    /// Boolean: the aggregate is explicitly truncated (row 7's fallback, §27.6.10).
    pub const TRUNCATED: usize = 9;
    /// The incorporated cancellation information (a `CancellationDescription`), or `nil`.
    pub const CANCELLATION: usize = 10;
    /// The failure of a scope's body as a `FailureDescription`, with the offer that it made (§10.8,
    /// §19.12.11); `nil` where the exception in [`CAUSE`] says it all, `true` where the description
    /// could not be made, and `false` where a program has set the cause.
    pub const BODY_FAILURE: usize = 11;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 12;
}

/// `TransactionFailure` instances (ADR-019 A.2, L.6–L.7; §19.8, §19.11.11; layout version 7):
/// the corpus `#instVars : [ 'description', 'tag', 'reason', 'minimal', 'origin' ]` after the
/// [`exception_object`] prefix. The standardized non-resumable `Error` of a transaction abort
/// whose information is not reconstructed typed: the runtime fills a fresh instance after the
/// rollback (descriptive delivery, L.4) or the one the process reserved at the attempt's entry,
/// without allocating (exhaustion, L.7). It retains no hidden reference (§19.8).
pub mod transaction_failure {
    /// `messageText` (the [`super::exception_object`] prefix): the tag's name.
    pub const MESSAGE_TEXT: usize = super::exception_object::MESSAGE_TEXT;
    /// `signalContext`.
    pub const SIGNAL_CONTEXT: usize = super::exception_object::SIGNAL_CONTEXT;
    /// `cause`.
    pub const CAUSE: usize = super::exception_object::CAUSE;
    /// `lapsedOffer`: what the [`DESCRIPTION`] has; under exhaustion `true` where an offer was omitted
    /// (§27.6.4), else `nil`.
    pub const LAPSED_OFFER: usize = super::exception_object::LAPSED_OFFER;
    /// The `FailureDescription` the export produced (the tag, the explicitly converted payloads,
    /// `isOmitted`, `isTruncated`, the bounded causes), or `nil` under exhaustion.
    pub const DESCRIPTION: usize = 4;
    /// The tag Symbol (the schema's tag, or the original class name), or `nil`.
    pub const TAG: usize = 5;
    /// Symbol: `#descriptive`, `#unsupported`, `#encodingExhaustion` or
    /// `#reconstructionExhaustion` (L.6).
    pub const REASON: usize = 6;
    /// The packed `MinimalFailure` (a SmallInteger, §27.6.4) under exhaustion, or `nil`.
    pub const MINIMAL: usize = 7;
    /// Symbol: `#error` when the exception that crossed was an `Error`, `#nonError` otherwise —
    /// decided by a class test, since extraction runs no application method (L.6).
    pub const ORIGIN: usize = 8;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 9;
}

/// A `SharedRegion` (ADR-019 A.2, J.1; §4.14.5; layout version 7): the boundary-shareable
/// capability to allocate into a shared region of ordinary objects — any holder may select it for
/// allocation — holding the region's owner-bound management capability, which `control` answers
/// to the managing principal only. Runtime-protected (the corpus declares no instance variables);
/// the `sharedRegion*` primitives reach the slots. No image carries one (J.8).
pub mod shared_region {
    /// SmallInteger: the `RegionId` of the region, of domain `Shared`.
    pub const REGION: usize = 0;
    /// The `RegionDescriptor` of the region.
    pub const DESCRIPTOR: usize = 1;
    /// SmallInteger: the pid of the managing principal (the creating process, or its actor's
    /// turn).
    pub const MANAGER: usize = 2;
    /// The `RegionControl` of the region (owner-bound, J.6).
    pub const CONTROL: usize = 3;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 4;
}

/// A `Task` (ADR-011 C.2; §8.11.3, §8.11.5–8.11.6): the owner-bound control handle of an
/// independent child; every use checks [`task_object::PRINCIPAL`] against the active process and fails with
/// `OwnershipError` otherwise, and a boundary rejects it (ADR-011 C.5). Runtime-protected, no
/// corpus instance variables.
///
/// [`PRIORITY`](task_object::PRIORITY) was appended at M2's exit (`Task >> priority`, ADR-011
/// C.4) without a layout-version change: a `Task` is owner-bound, so no global, class-side
/// variable or shared cell may hold one (ADR-011 E.3) and no image contains one.
pub mod task_object {
    /// SmallInteger: the packed `ChildIdx`, or `nil` once terminal.
    pub const CHILD: usize = 0;
    /// SmallInteger: the pid of the controlling principal.
    pub const PRINCIPAL: usize = 1;
    /// The [`super::future_object`] that `observation` answers.
    pub const OBSERVATION: usize = 2;
    /// SmallInteger: permission bits; [`PERMISSION_PRIORITY`] allows `priority:`.
    pub const PERMISSIONS: usize = 3;
    /// Array of two SmallIntegers: the inclusive band range `priority:` accepts.
    pub const PRIORITY_RANGE: usize = 4;
    /// SmallInteger: the child's base priority (its band, §8.11.6), as the principal last set
    /// it or the child inherited it; kept once the task is terminal, so `priority` answers the
    /// base priority the task ran with.
    pub const PRIORITY: usize = 5;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 6;
    /// [`PERMISSIONS`] bit: the holder may change the base priority within [`PRIORITY_RANGE`].
    pub const PERMISSION_PRIORITY: i64 = 1;
}

/// A `CancellationCapability` (ADR-011 C.2; §8.11.4): a bearer capability to request the
/// cancellation of one child. It holds no reference to the target `Process`, only its identity
/// hash, so possession grants nothing beyond `cancel` and `isActive`; passage delegates
/// (E-33.6-22). Runtime-protected.
pub mod cancellation_capability {
    /// SmallInteger: the packed `ChildIdx`, or `nil` once terminal.
    pub const CHILD: usize = 0;
    /// SmallInteger: the identity hash of the target `Process` object (identity only).
    pub const TARGET_HASH: usize = 1;
    /// Symbol: `#active` or `#ended`.
    pub const STATUS: usize = 2;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 3;
}

/// `Outcome` instances (ADR-011 C.2; §9.8): the corpus `#instVars : [ 'variant', 'payload' ]`.
/// A fresh read-only identity object (tag [`crate::Tag::VALUE`], like
/// [`footprint_descriptor_object`]) per `awaitOutcome`, wrapping the same payload identity
/// (§9.8.4); it never signals the producer's failure or delivers its cancellation.
pub mod outcome_object {
    /// Symbol: `#succeeded`, `#failed` or `#cancelled`.
    pub const VARIANT: usize = 0;
    /// The result, the `FailureDescription` (or SmallInteger-encoded minimal failure) or the
    /// `CancellationDescription`.
    pub const PAYLOAD: usize = 1;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 2;
}

/// `FailureDescription` instances (ADR-011 C.2, F.2; §19.11): the corpus `#instVars : [ 'tag',
/// 'schema', 'className', 'delivery', 'messageText', 'fields', 'causes', 'omitted', 'truncated',
/// 'reason', 'origin', 'lapsedOffer', 'exceptionClass', 'withheld' ]`. The safe failure description
/// the trusted encoder produces at settlement with `AllocationClass::Reporting`; read-only (tag
/// [`crate::Tag::VALUE`]) so that every observer may read it (§19.11.10). The summary of an offer is
/// one too, made for every holder (§19.12.3; ADR-041 H.2).
pub mod failure_description {
    /// Symbol: the schema's tag name, or the class name when delivered descriptively.
    pub const TAG: usize = 0;
    /// The `ExceptionEscapeSchema` whose identity is the nominal tag (§19.11.2), or `nil`.
    pub const SCHEMA: usize = 1;
    /// Symbol: the name of the exception class.
    pub const CLASS_NAME: usize = 2;
    /// Symbol: `#typed`, `#descriptive` or `#minimal`; in the summary of an offer `#descriptive` or
    /// `#fallback`.
    pub const DELIVERY: usize = 3;
    /// String: the encoded `messageText`, or `nil`.
    pub const MESSAGE_TEXT: usize = 4;
    /// Array of `(field Symbol, encoded value)` pairs in schema order, or `nil`.
    pub const FIELDS: usize = 5;
    /// Array of `FailureDescription`s: the encoded `cause` chain, bounded by the schema's
    /// `causalLimit` (F-34.3-183); in the outcome of a process and at a transaction's abort
    /// boundary beside that limit the child failures of a structured failure (§19.11.9), and last,
    /// in an outcome, the cancellation that was under way (§8.9): a descriptive one, tag and class
    /// name `#CancellationDescription`.
    pub const CAUSES: usize = 6;
    /// Boolean: a declared field was omitted (not read, or found inadmissible; §19.11.6).
    pub const OMITTED: usize = 7;
    /// Boolean: text, a sequence or the causes were cut, or a value did not fit.
    pub const TRUNCATED: usize = 8;
    /// Symbol: the §27.6.4 reason when the description stands for a minimal failure, in the fallback
    /// summary of an offer why it has no field (`#noSchema`, `#withheldField`, `#tooLarge`), else
    /// `nil`.
    pub const REASON: usize = 9;
    /// SmallInteger: the origin code of the failure.
    pub const ORIGIN: usize = 10;
    /// The [`super::offer_description`] of the offer that lapsed when the failure left its process
    /// or transaction (§19.12.11), `nil` where there was none, or `true` where there was one that
    /// could not be described (§27.6.4): the omission needs no allocation.
    pub const LAPSED_OFFER: usize = 11;
    /// In the summary of an offer the exact class of the signalled exception (§19.12.3); else `nil`.
    pub const EXCEPTION_CLASS: usize = 12;
    /// In the summary of an offer a read-only Array of the names of the fields that carry an
    /// alternative instead of their value (§19.12.3); else `nil`.
    pub const WITHHELD: usize = 13;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 14;
}

/// `OfferDescription` instances (ADR-041 H.1; §19.12.3, §19.12.11; layout version 14): the corpus
/// `#instVars : [ 'identity', 'summary', 'rows', 'origin', 'position', 'disposition',
/// 'atAbortBoundary', 'truncated' ]`. Made by the runtime alone; read-only (tag
/// [`crate::Tag::VALUE`]), and with everything it holds admissible for every process, so that it
/// passes every boundary. It permits nothing (§19.12.14).
pub mod offer_description {
    /// The identity of the offer: a fresh read-only object that nothing but the descriptions of this
    /// offer holds. The pending offer and the lapsed one are two descriptions with one identity.
    pub const IDENTITY: usize = 0;
    /// The [`super::failure_description`] of the exception, made for every holder.
    pub const SUMMARY: usize = 1;
    /// Read-only Array of the offered restarts, innermost first, each an [`super::offered_restart`].
    pub const ROWS: usize = 2;
    /// SmallInteger: the pid of the offering process.
    pub const ORIGIN: usize = 3;
    /// SmallInteger: the logical position of the offering invocation in its operation, or `nil`.
    pub const POSITION: usize = 4;
    /// Symbol: `#unanswered`, `#declined` or `#abandoned` (§19.12.11); `nil` while the offer is
    /// pending.
    pub const DISPOSITION: usize = 5;
    /// Boolean: the offer lapsed at the abort boundary of a transaction (§19.12.11).
    pub const AT_ABORT_BOUNDARY: usize = 6;
    /// Boolean: restarts beyond the limit were left out, or a report text was cut.
    pub const TRUNCATED: usize = 7;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 8;
}

/// One restart of an [`offer_description`] (ADR-041 H.1; §19.12.3): a read-only Array.
pub mod offered_restart {
    /// Symbol: the name.
    pub const NAME: usize = 0;
    /// String: the report text, or `nil`.
    pub const REPORT: usize = 1;
    /// The declaration (ADR-041 D): a `LiteralArray` of pairs, each a `LiteralArray` of the
    /// parameter's name and its kind.
    pub const DECLARATION: usize = 2;
    /// Boolean: the standard restart of the signal, `#resume` (§5.5.5).
    pub const STANDARD: usize = 3;
    /// Number of elements.
    pub const LENGTH: usize = 4;
}

/// `LiveOffer` instances (ADR-041 J.5; §19.12.9; layout version 14): the corpus `#instVars : [
/// 'record', 'description', 'owner' ]`. The handle by which the supervising process answers a pending offer;
/// every use checks that process, and every boundary refuses the handle.
pub mod live_offer {
    /// SmallInteger: the packed index of the offer's record in the ledger, whose generation makes a
    /// stale handle harmless.
    pub const RECORD: usize = 0;
    /// The [`super::offer_description`].
    pub const DESCRIPTION: usize = 1;
    /// SmallInteger: the pid of the supervising process. The caller is checked before the state, and
    /// an offer that has ended has no record to ask.
    pub const OWNER: usize = 2;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 3;
}

/// `AnswerPlan` instances (ADR-041 F; §19.12.6; layout version 14): the corpus `#instVars : [
/// 'rows' ]`. Made by the primitive `answerPlanMake` alone; read-only (tag [`crate::Tag::VALUE`]).
pub mod answer_plan {
    /// Read-only Array of the entries in order, each an [`super::answer_plan_row`].
    pub const ROWS: usize = 0;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 1;
}

/// One entry of an [`answer_plan`]: a read-only Array.
pub mod answer_plan_row {
    /// Symbol: how [`SELECTOR`] selects: `#kindOf`, `#exactly`, `#tag` or `#every`.
    pub const SELECTOR_KIND: usize = 0;
    /// `#kindOf`: a read-only Array of exception classes; `#exactly`: the class; `#tag`: the
    /// [`super::exception_escape_schema`] whose identity is the tag; `#every`: `nil`.
    pub const SELECTOR: usize = 1;
    /// Symbol: the name of the restart.
    pub const RESTART: usize = 2;
    /// Read-only Array of the arguments.
    pub const ARGUMENTS: usize = 3;
    /// A positive Integer of any size: how often the entry applies at most in one evaluation of the
    /// governed block.
    pub const BOUND: usize = 4;
    /// Number of elements.
    pub const LENGTH: usize = 5;
}

/// `CancellationDescription` instances (ADR-011 C.2; §8.5, §8.8): the corpus `#instVars : [
/// 'reason', 'origin' ]`; the read-only payload of a cancelled outcome.
pub mod cancellation_description {
    /// The reason value the cancellation request carried, or `nil`.
    pub const REASON: usize = 0;
    /// SmallInteger: the origin code of the request.
    pub const ORIGIN: usize = 1;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 2;
}

/// The storage object behind a `SharedStorage` (ADR-011 C.2, E; §4.14, §28.2): runtime-protected,
/// never application-visible. [`shared_storage_object::NAMED_SLOTS`] named slots are followed by
/// `2 · SIZE` indexed words, cell `i` being `(value, orec)` at
/// [`shared_storage_object::value_slot`]`(i)` and [`shared_storage_object::orec_slot`]`(i)`. The
/// cells are reached only through the `shared*` primitives, which are therefore the one access
/// barrier of those locations (ADR-006 hook 1). The orec is a SmallInteger — an immediate,
/// invisible to the collector and never a reference — whose low
/// [`shared_storage_object::OREC_STATE_BITS`] bits are the
/// state and whose remaining bits are the version, attempt or lease id (ADR-006).
pub mod shared_storage_object {
    /// SmallInteger: the count of the read-only loans of the whole storage in the low
    /// [`READONLY_COUNT_BITS`] bits, then [`PARTS_LENT`], [`EXCLUSIVE_ACTIVE`] and
    /// [`PENDING_EXTERNAL`] (§4.16.6; ADR-006 anti-starvation), and since slice WS-K89 [`WATCHED`]
    /// above them.
    pub const STATE: usize = 0;
    /// SmallInteger: the managing principal (the holder of the control), as the control's
    /// [`super::shared_storage_control::PRINCIPAL`] names it, or `nil`.
    pub const MANAGER: usize = 1;
    /// SmallInteger: the number of cells.
    pub const SIZE: usize = 2;
    /// Number of named slots; the indexed cells start here.
    pub const NAMED_SLOTS: usize = 3;
    /// Words per cell: the value and its orec.
    pub const CELL_STRIDE: usize = 2;
    /// Bits of [`STATE`] holding the count of the read-only grants over the whole storage.
    pub const READONLY_COUNT_BITS: u32 = 29;
    /// Mask of the read-only grant count in [`STATE`].
    pub const READONLY_COUNT_MASK: i64 = (1 << READONLY_COUNT_BITS) - 1;
    /// [`STATE`] bit: a grant over a part of the storage lives (§4.14.1; ADR-018, layout version
    /// 16). Which cells it covers their orecs say: [`OREC_LENT`] or [`OREC_GRANTED`].
    pub const PARTS_LENT: i64 = 1 << READONLY_COUNT_BITS;
    /// [`STATE`] bit: an exclusive grant over the whole storage is active (M4 borrows).
    pub const EXCLUSIVE_ACTIVE: i64 = 1 << (READONLY_COUNT_BITS + 1);
    /// The bits of [`STATE`] that a grant sets, over the whole storage or a part of it.
    pub const GRANTS_MASK: i64 = READONLY_COUNT_MASK | PARTS_LENT | EXCLUSIVE_ACTIVE;
    /// [`STATE`] bit: an external writer waits for the grant to end, so a re-grant must not
    /// starve it.
    pub const PENDING_EXTERNAL: i64 = 1 << (READONLY_COUNT_BITS + 2);
    /// [`STATE`] bit (slice WS-K89; ADR-019's note of the slice): a process may watch a cell of
    /// the storage (`mt_authority::watch`), so a store's announcement takes the registry's lock;
    /// clear, it costs the one load of this word. Set and cleared under the registry's lock; no
    /// grant reads it (every grant's test masks its own bits).
    pub const WATCHED: i64 = 1 << (READONLY_COUNT_BITS + 3);
    /// Low bits of an orec word holding its state.
    pub const OREC_STATE_BITS: u32 = 2;
    /// Mask of the orec state.
    pub const OREC_STATE_MASK: i64 = (1 << OREC_STATE_BITS) - 1;
    /// Orec state `Unlocked(version)`; every cell starts as `Unlocked(0)`.
    pub const OREC_UNLOCKED: i64 = 0b00;
    /// Orec state `TxLocked(attempt)` (never observed before M5).
    pub const OREC_TX_LOCKED: i64 = 0b01;
    /// Orec state `Granted(lease)` (M4): an ordinary exclusive grant covers the cell.
    pub const OREC_GRANTED: i64 = 0b10;
    /// Orec state `Lent(version)` (layout version 16): a grant over a part of the storage covers the
    /// cell and leaves it its version, a read-only one or a transaction-local one.
    pub const OREC_LENT: i64 = 0b11;

    /// The slot of the value of cell `i` (0-based; the corpus index is `i + 1`).
    pub const fn value_slot(i: usize) -> usize {
        NAMED_SLOTS + CELL_STRIDE * i
    }

    /// The slot of the orec of cell `i`.
    pub const fn orec_slot(i: usize) -> usize {
        value_slot(i) + 1
    }

    /// The total slot count of a storage of `size` cells.
    pub const fn slot_count(size: usize) -> usize {
        NAMED_SLOTS + CELL_STRIDE * size
    }
}

/// A `SharedReference` (ADR-011 C.2, E.1; §4.14.3): a bearer capability for the cells of one
/// storage, read-write or read-only; `readOnly` derives a read-only reference and is not
/// reversible. Runtime-protected; it replaces ADR-002's `SharedRef { region, mode }` — a shared
/// storage has no region record. A boundary passes it with its mode (ADR-011 C.5, F-34.3-147).
pub mod shared_reference {
    /// The [`super::shared_storage_object`].
    pub const STORAGE: usize = 0;
    /// Symbol: `#readWrite` or `#readOnly`.
    pub const MODE: usize = 1;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 2;
}

/// A `SharedStorageControl` (ADR-011 C.2; §4.14): the owner-bound management capability of a
/// storage, answered by `SharedStorage class >> managedSize:initial:`; `readWrite` and
/// `readOnly` derive the references for the principal only. Runtime-protected; a boundary
/// rejects it (owner-bound).
pub mod shared_storage_control {
    /// The [`super::shared_storage_object`].
    pub const STORAGE: usize = 0;
    /// SmallInteger: the principal (§4.14.4, "the creating process or actor domain"): a process by
    /// its pid, or an actor by its packed id `p` as `-1 - p` (layout version 16;
    /// `mt_authority::Domain::manager_payload`).
    pub const PRINCIPAL: usize = 1;
    /// Array of the storage's registered range descriptors in registration order, valid or not, or
    /// `nil` before the first (layout version 16). The same slot as
    /// [`super::region_control_object::FOOTPRINTS`].
    pub const FOOTPRINTS: usize = 2;
    /// SmallInteger: number of registrations in use in [`FOOTPRINTS`]; the same slot as
    /// [`super::region_control_object::FOOTPRINT_COUNT`].
    pub const FOOTPRINT_COUNT: usize = 3;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 4;
}

/// `TransferUnit` instances (ADR-011 C.2; §4.17): the corpus `#instVars : [ 'region', 'unit' ]`;
/// a read-only descriptor (tag [`crate::Tag::VALUE`]) of a sealed region that grants nothing
/// (§4.11.2). The unit itself is the region; the sealing and escrow state live in the authority
/// tables and the endpoint record, not here.
pub mod transfer_unit {
    /// The `RegionDescriptor` of the sealed region.
    pub const REGION: usize = 0;
    /// SmallInteger: the runtime `UnitId`.
    pub const UNIT: usize = 1;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 2;
}

/// `TransferResult` instances (ADR-011 C.2; §4.18, §33.5): the corpus `#instVars : [ 'unit',
/// 'root' ]`; the read-only descriptor a transfer-mode child answers, naming the unit and the
/// root object inside it. A boundary rejects it except as the result of a transfer-mode child
/// (§7.5, ADR-011 C.5).
pub mod transfer_result {
    /// The [`super::transfer_unit`] descriptor.
    pub const UNIT: usize = 0;
    /// The root object of the unit.
    pub const ROOT: usize = 1;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 2;
}

/// A `TransferArgument` (§15.11.2; ADR-017's amendment on units in messages): one sealed unit and a root for a
/// message to an actor. Runtime-protected, and one object for everybody who holds it: the message takes it
/// along as it is. The class is found by its name and is no well-known class.
pub mod transfer_argument {
    /// The [`super::transfer_unit`] descriptor.
    pub const UNIT: usize = 0;
    /// The root: storage in the unit, or a value.
    pub const ROOT: usize = 1;
    /// SmallInteger: [`PREPARED`] or [`ACCEPTED`].
    pub const STATE: usize = 2;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 3;
    /// Created, and accepted with no message: the unit is its owner's.
    pub const PREPARED: i64 = 0;
    /// Accepted with a message. Terminal.
    pub const ACCEPTED: i64 = 1;
}

/// A `TransferReceiver` (ADR-011 C.2, C.5; §4.18–4.20): the single-recipient endpoint through
/// which an exclusive result moves. Runtime-protected; while the endpoint record lives,
/// [`transfer_receiver::ENDPOINT`] indexes it, and the terminal state, the result and the origin
/// of a packed result are copied here at settlement. `state` is open to any holder (§4.18.4); `claim` and `abandon` check
/// [`transfer_receiver::RECIPIENT`] against the
/// active process before inspecting anything (§8.11.8). The reference passes a boundary as a
/// non-authorising reference, like a `Process` reference.
pub mod transfer_receiver {
    /// SmallInteger: the packed `EndpointIdx` (`mt_core::EndpointIdx`), or `nil` once terminal.
    pub const ENDPOINT: usize = 0;
    /// SmallInteger: the pid of the recipient domain.
    pub const RECIPIENT: usize = 1;
    /// Symbol: `#pending`, `#ready`, `#claimed`, `#abandoned`, `#failed` or `#cancelled`.
    pub const STATE: usize = 2;
    /// A `FailureDescription`, a `CancellationDescription`, a SmallInteger-encoded minimal record, or
    /// `nil`, also after a claim: the root is the claimer's then (§4.12.4).
    pub const RESULT: usize = 3;
    /// SmallInteger: the origin pid of a packed minimal record in [`RESULT`], or `nil` (layout
    /// version 5, ADR-018 A.1; see [`super::future_object::ORIGIN`]).
    pub const ORIGIN: usize = 4;
    /// SmallInteger: the pid of the process that supervises the bound producer (§19.12.12; ADR-041
    /// K; layout version 14), or `nil` without a producer or for an unsupervised one. Written once,
    /// when the producer is accepted: after the endpoint has settled nothing else tells.
    pub const SUPERVISOR: usize = 5;
    /// SmallInteger: the receiving domain (§4.18.1), a process by its pid, or an actor by
    /// its packed id `p` as `-1 - p` (`mt_authority::Domain::manager_payload`). The process of [`RECIPIENT`]
    /// may be a turn that has ended when the actor asks for the region.
    pub const DOMAIN: usize = 6;
    /// The `RegionDescriptor` of the claimed unit's region (§4.19.2), or `nil` before the
    /// claim. It names the region and holds nothing of it.
    pub const REGION: usize = 7;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 8;
}

/// An `ActorReference` (ADR-017 A.1; §13, §15.8): the shareable identity of one actor. Every
/// holder holds the same object, so `==` is actor identity, and it stays valid after
/// termination and after the actor's record is reclaimed: its id then names nobody, so the
/// reference answers `#terminated`, keeps its name and refuses every send before acceptance
/// (ADR-017 amendment "M4 slice 0"). Runtime-protected (tag 0); the corpus reaches the slots
/// through the `actor*` primitives. A boundary passes it as a protocol object and stops the walk
/// (ADR-011 C.5): a reference reaches the actor only through `actorSend` and grants no turn
/// authority (§14.1). Layout version 4 removed the third slot, `STATE`, a lifecycle cache that
/// nothing read (the A4.7 review; ADR-017 D17).
pub mod actor_reference {
    /// SmallInteger: the packed `ActorId` (slot and generation, `mt_core::ActorId::pack`).
    pub const ACTOR: usize = 0;
    /// The spawn name (a String value), or `nil`.
    pub const NAME: usize = 1;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 2;
}

/// An `ActorControl` (ADR-017 A.1, E.2): the owner-bound control handle of an actor, answered
/// by `Actor spawn:` to the spawner and by `Actor currentControl` to a turn of the actor.
/// Runtime-protected; every use checks [`actor_control::PRINCIPAL`] against the active process
/// (`OwnershipError` otherwise) and a boundary rejects it (ADR-011 C.5, like a `Task`).
pub mod actor_control {
    /// SmallInteger: the packed `ActorId` (slot and generation).
    pub const ACTOR: usize = 0;
    /// SmallInteger: the pid of the principal (the spawner, or the turn that asked).
    pub const PRINCIPAL: usize = 1;
    /// The [`super::actor_reference`].
    pub const REFERENCE: usize = 2;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 3;
}

/// An `ActorMessage` (ADR-017 A.1, B.2, C.5): one accepted message between acceptance and turn
/// start, and the receiver of the turn's entry send `runOn:`. Runtime-protected and never
/// answered to the sender: its arguments are copied into a runtime-protected Array at
/// acceptance, so the sender can neither read nor change the message afterwards (§15.2).
pub mod actor_message {
    /// Symbol: the selector the turn performs.
    pub const SELECTOR: usize = 0;
    /// A runtime-protected Array of the validated arguments.
    pub const ARGUMENTS: usize = 1;
    /// Symbol `#init`, `#send` or `#request`.
    pub const KIND: usize = 2;
    /// SmallInteger: the sender's pid, the trace link of §13.3 (identity only).
    pub const SENDER: usize = 3;
    /// Number of slots every message has. Behind them come `binding, value` pairs, none as a rule: who
    /// the sender changes code for (`ChangeJournalBinding`), as its process had it bound when the
    /// message was made. A message without any says that nobody had said.
    pub const SLOT_COUNT: usize = 4;
}

/// `ActorFailureReport` instances (ADR-017 C.6, E.2; §15.4): the corpus `#instVars : [ 'actor',
/// 'selector', 'kind', 'description' ]`. A read-only identity object (tag
/// [`crate::Tag::VALUE`]) that the runtime builds after a one-way turn failed (`#failed`, with
/// the safe `FailureDescription`) or after closing discarded an unstarted one-way message
/// (`#discarded`, selector only), and sends to the actor's reporter.
pub mod actor_failure_report {
    /// The [`super::actor_reference`] of the reporting actor.
    pub const ACTOR: usize = 0;
    /// Symbol: the selector of the failed or discarded message.
    pub const SELECTOR: usize = 1;
    /// Symbol `#failed` or `#discarded`.
    pub const KIND: usize = 2;
    /// The `FailureDescription` of a failed turn, or `nil`.
    pub const DESCRIPTION: usize = 3;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 4;
}

/// `ActorSpec` values (ADR-017 E.1): the corpus `#fields : [ #name, #capacity, #admission,
/// #pool, #priority, #reporter, #arguments ]`, read by position by `actorSpawn`.
pub mod actor_spec {
    /// A String value naming the actor, or `nil`.
    pub const NAME: usize = 0;
    /// A positive SmallInteger mailbox capacity, or `nil` for an unbounded mailbox (Companion
    /// §3.1).
    pub const CAPACITY: usize = 1;
    /// Symbol `#reject` or `#wait` (Companion §3.2), or `nil` for `#reject`.
    pub const ADMISSION: usize = 2;
    /// Symbol `#default` or `#secondary`, or `nil` for the spawner's pool (§13.3, §6.6).
    pub const POOL: usize = 3;
    /// SmallInteger band 0–2, or `nil` for the spawner's band.
    pub const PRIORITY: usize = 4;
    /// The reporter of one-way failures: an `ActorReference`, or `nil` (§15.4).
    pub const REPORTER: usize = 5;
    /// The argument of `newActorBehaviour:` (deeply shareable), or `nil`.
    pub const ARGUMENTS: usize = 6;
    /// Number of fields.
    pub const SLOT_COUNT: usize = 7;
}

/// One entry of the persisted actor table (ADR-017 H; persisted root 1 of an image): a
/// runtime-protected Array per idle accepting actor, in spawn order, so an image carries its idle
/// actors. The actor's id is the one its reference's `ACTOR` slot holds (layout version 4: the
/// position no longer names the actor, and terminated actors do not travel — a reference to one
/// restores as a terminated reference, ADR-017 amendment "M4 slice 0").
pub mod actor_table_entry {
    /// The [`super::actor_reference`].
    pub const REFERENCE: usize = 0;
    /// The behaviour object (actor-owned).
    pub const BEHAVIOUR: usize = 1;
    /// A runtime-protected Array of SmallIntegers: the root tags of the actor's regions, home
    /// first.
    pub const REGION_TAGS: usize = 2;
    /// SmallInteger: the lifecycle state, always 0 (accepting) since layout version 4: only
    /// idle accepting actors travel (1 closing and 2 terminated are refused as malformed).
    pub const STATE: usize = 3;
    /// SmallInteger capacity, or `nil` for an unbounded mailbox.
    pub const CAPACITY: usize = 4;
    /// SmallInteger: 0 reject, 1 wait.
    pub const ADMISSION: usize = 5;
    /// SmallInteger: the pool (0 default, 1 secondary).
    pub const POOL: usize = 6;
    /// SmallInteger: the band.
    pub const BAND: usize = 7;
    /// The name, or `nil`.
    pub const NAME: usize = 8;
    /// The reporter, or `nil`.
    pub const REPORTER: usize = 9;
    /// The declared initialization environment, or `nil` (empty in M3, ADR-017 open question 5).
    pub const ENVIRONMENT: usize = 10;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 11;
}

/// The session's high-water marks (ADR-017 H, persisted root 2 of an image that ever had an
/// actor): a runtime-protected Array of SmallIntegers that the restore retires, so that no
/// region id, tag or actor id a saved object may carry is ever issued again.
pub mod session_marks {
    /// The region high-water mark of the saving session: one past the highest region id it
    /// issued (region ids below it are retired). Since layout version 5 the tables hold regions
    /// by id and may retire some (ADR-018 A.7, G.3), so this is the mark, not a count of live
    /// regions.
    pub const REGION_COUNT: usize = 0;
    /// The next subdivision tag the saving session would have issued (tags below it are
    /// retired).
    pub const NEXT_TAG: usize = 1;
    /// The actor table's slots (layout version 4): a runtime-protected Array with one entry per
    /// slot, the generation the slot's next actor takes — every actor id the saving session
    /// issued for the slot has a smaller one — or `nil` for a retired slot. The restored table
    /// starts every slot there, so a reference or a control naming a terminated or reclaimed
    /// actor never names a later one.
    pub const ACTOR_SLOTS: usize = 2;
    /// The footprint high-water mark (layout version 16): one past the highest footprint id the
    /// saving session issued. No registration lives on in an image, so a saved descriptor is
    /// invalid in the restored session, whose own footprints begin here.
    pub const FOOTPRINT_COUNT: usize = 3;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 4;
}

/// The format of the special-objects array and the other plain pointer objects of this module.
pub const POINTER_FORMAT: Format = Format::Pointers;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_subclasses_count_is_its_first_nil() {
        // Slice WS-K81: every length to 9, every count up to it, the spare room after it nil.
        for length in 0..10 {
            for count in 0..=length {
                assert_eq!(class_object::subclass_count(length, |i| i >= count), count);
            }
        }
    }

    fn distinct(values: &[usize], count: usize) {
        let mut seen = vec![false; count];
        for &v in values {
            assert!(v < count, "{v} >= {count}");
            assert!(!seen[v], "slot {v} used twice");
            seen[v] = true;
        }
        assert!(seen.iter().all(|&s| s), "gap in slot numbering");
    }

    #[test]
    fn special_objects_are_dense_and_distinct() {
        use special_objects::*;
        distinct(
            &[
                NIL,
                TRUE,
                FALSE,
                SMALLTALK,
                CLASS_TABLE,
                SYMBOL_TABLE,
                ENTRY_POINT,
                GLOBALS,
                SPECIAL_SELECTORS,
                WELL_KNOWN_CLASSES,
            ],
            COUNT,
        );
    }

    #[test]
    fn well_known_classes_match_their_names() {
        use well_known_classes::*;
        assert_eq!(NAMES.len(), COUNT);
        assert_eq!(NAMES[OBJECT], "Object");
        assert_eq!(NAMES[SMALL_INTEGER], "SmallInteger");
        assert_eq!(NAMES[SUBSCRIPT_OUT_OF_BOUNDS], "SubscriptOutOfBounds");
        // Layout version 2 appended ADR-011's classes after the 32 of version 1.
        assert_eq!(FUTURE, 32);
        assert_eq!(NAMES[FUTURE], "Future");
        assert_eq!(NAMES[INVALID_CAPTURE], "InvalidCapture");
        // Layout version 3 appended ADR-016's two after them, then ADR-017's actor classes.
        assert_eq!(NAMES[EXPORT_PROJECTION], "ExportProjection");
        assert_eq!(NAMES[PROJECTED_DESCRIPTION], "ProjectedDescription");
        assert_eq!(ACTOR_REFERENCE, 52);
        assert_eq!(NAMES[ACTOR_REFERENCE], "ActorReference");
        assert_eq!(NAMES[ACTOR_SPEC], "ActorSpec");
        assert_eq!(NAMES[MAILBOX_FULL], "MailboxFull");
        // Layout version 5 appended ADR-018's fourteen after the actor classes.
        assert_eq!(TASK_SCOPE, 60);
        assert_eq!(NAMES[TASK_SCOPE], "TaskScope");
        assert_eq!(NAMES[BORROW_LEASE], "BorrowLease");
        assert_eq!(NAMES[STRUCTURED_FAILURE], "StructuredFailure");
        assert_eq!(NAMES[SCOPE_STATE_ERROR], "ScopeStateError");
        // Layout version 6 dropped the last one, AllocationDelegationDepthExceeded, and version 7
        // appended ADR-019's three in its place and after it.
        assert_eq!(TRANSACTION_FAILURE, 73);
        assert_eq!(NAMES[TRANSACTION_FAILURE], "TransactionFailure");
        assert_eq!(NAMES[ACCESS_SUSPENDED], "AccessSuspended");
        assert_eq!(NAMES[SHARED_REGION], "SharedRegion");
        // Layout version 14 appended the class of array literals (ADR-042 B).
        assert_eq!(NAMES[LITERAL_ARRAY], "LiteralArray");
        assert_eq!(NAMES[OFFER_DESCRIPTION], "OfferDescription");
        assert_eq!(NAMES[LIVE_OFFER], "LiveOffer");
        assert_eq!(NAMES[ANSWER_PLAN], "AnswerPlan");
        // Layout version 15 (ADR-T01 F row H1) appended the third root and the
        // stand-ins' protocol.
        assert_eq!(REMOTE_OBJECT, ANSWER_PLAN + 1);
        assert_eq!(NAMES[REMOTE_OBJECT], "RemoteObject");
        assert_eq!(NAMES[REMOTE_STAND_IN], "RemoteStandIn");
        // Layout version 18 (Foundation §28.1) appended the environment of an activation.
        assert_eq!(NAMES[VARIABLE_ENVIRONMENT], "VariableEnvironment");
        assert_eq!(COUNT, VARIABLE_ENVIRONMENT + 1);
        let mut sorted = NAMES.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), COUNT, "duplicate well-known class name");
    }

    #[test]
    fn class_object_slots_are_dense() {
        use class_object::*;
        distinct(
            &[
                SUPERCLASS,
                METHOD_DICTIONARY,
                FORMAT,
                NAME,
                INSTANCE_VARIABLE_NAMES,
                CLASS_VARIABLES,
                CATEGORY,
                COMMENT,
                THIS_CLASS,
                CLASS_INDEX,
                KIND,
                DESCRIPTOR,
                SUBCLASSES,
                PACKAGE,
                DOMAIN,
                EXPORT_PROJECTION,
            ],
            SLOT_COUNT,
        );
    }

    #[test]
    fn export_projection_and_projected_description_layouts_are_dense() {
        use export_projection as ep;
        use projected_description as pd;
        distinct(
            &[
                ep::PROJECTED_CLASS,
                ep::VERSION,
                ep::FIELDS,
                ep::KERNEL,
                ep::DEPTH_LIMIT,
                ep::NODE_LIMIT,
                ep::BYTE_LIMIT,
                ep::SEQUENCE_LIMIT,
            ],
            ep::SLOT_COUNT,
        );
        distinct(
            &[
                pd::PROJECTION,
                pd::CLASS_NAME,
                pd::FIELD_NAMES,
                pd::FIELD_VALUES,
                pd::MARKS,
                pd::TRUNCATION,
            ],
            pd::SLOT_COUNT,
        );
        let marks = [
            pd::MARK_TRUNCATED,
            pd::MARK_CYCLE,
            pd::MARK_UNREADABLE,
            pd::MARK_NO_PROJECTION,
            pd::MARK_INHERITED,
        ];
        assert_eq!(marks.iter().fold(0, |all, m| all | m), 31, "one bit each");
    }

    #[test]
    fn format_encoding_round_trips() {
        for format in Format::ALL {
            for named in [0u32, 1, 15, 1 << 20] {
                let encoded = class_object::encode(format, named);
                assert_eq!(class_object::decode(encoded), Some((format, named)));
            }
        }
        assert_eq!(class_object::decode(0xFF), None);
    }

    #[test]
    fn facility_layouts_are_dense() {
        distinct(
            &[
                future_object::CHILD,
                future_object::STATE,
                future_object::OUTCOME,
                future_object::ORIGIN,
                future_object::KIND,
                future_object::SUPERVISOR,
            ],
            future_object::SLOT_COUNT,
        );
        distinct(
            &[
                task_object::CHILD,
                task_object::PRINCIPAL,
                task_object::OBSERVATION,
                task_object::PERMISSIONS,
                task_object::PRIORITY_RANGE,
                task_object::PRIORITY,
            ],
            task_object::SLOT_COUNT,
        );
        distinct(
            &[
                cancellation_capability::CHILD,
                cancellation_capability::TARGET_HASH,
                cancellation_capability::STATUS,
            ],
            cancellation_capability::SLOT_COUNT,
        );
        distinct(
            &[outcome_object::VARIANT, outcome_object::PAYLOAD],
            outcome_object::SLOT_COUNT,
        );
        distinct(
            &[
                failure_description::TAG,
                failure_description::SCHEMA,
                failure_description::CLASS_NAME,
                failure_description::DELIVERY,
                failure_description::MESSAGE_TEXT,
                failure_description::FIELDS,
                failure_description::CAUSES,
                failure_description::OMITTED,
                failure_description::TRUNCATED,
                failure_description::REASON,
                failure_description::ORIGIN,
                failure_description::LAPSED_OFFER,
                failure_description::EXCEPTION_CLASS,
                failure_description::WITHHELD,
            ],
            failure_description::SLOT_COUNT,
        );
        distinct(
            &[
                cancellation_description::REASON,
                cancellation_description::ORIGIN,
            ],
            cancellation_description::SLOT_COUNT,
        );
        distinct(
            &[
                shared_storage_object::STATE,
                shared_storage_object::MANAGER,
                shared_storage_object::SIZE,
            ],
            shared_storage_object::NAMED_SLOTS,
        );
        distinct(
            &[shared_reference::STORAGE, shared_reference::MODE],
            shared_reference::SLOT_COUNT,
        );
        distinct(
            &[
                shared_storage_control::STORAGE,
                shared_storage_control::PRINCIPAL,
                shared_storage_control::FOOTPRINTS,
                shared_storage_control::FOOTPRINT_COUNT,
            ],
            shared_storage_control::SLOT_COUNT,
        );
        distinct(
            &[transfer_unit::REGION, transfer_unit::UNIT],
            transfer_unit::SLOT_COUNT,
        );
        distinct(
            &[transfer_result::UNIT, transfer_result::ROOT],
            transfer_result::SLOT_COUNT,
        );
        distinct(
            &[
                transfer_receiver::ENDPOINT,
                transfer_receiver::RECIPIENT,
                transfer_receiver::STATE,
                transfer_receiver::RESULT,
                transfer_receiver::ORIGIN,
                transfer_receiver::SUPERVISOR,
                transfer_receiver::DOMAIN,
                transfer_receiver::REGION,
            ],
            transfer_receiver::SLOT_COUNT,
        );
        distinct(
            &[
                process_object::PID,
                process_object::NAME,
                process_object::BAND,
            ],
            process_object::SLOT_COUNT,
        );
    }

    #[test]
    fn shared_storage_cells_follow_the_named_slots() {
        use shared_storage_object::*;
        assert_eq!(value_slot(0), NAMED_SLOTS);
        assert_eq!(orec_slot(0), NAMED_SLOTS + 1);
        assert_eq!(value_slot(5), NAMED_SLOTS + 10);
        assert_eq!(orec_slot(5), NAMED_SLOTS + 11);
        assert_eq!(slot_count(0), NAMED_SLOTS);
        assert_eq!(slot_count(4), NAMED_SLOTS + 8);
        // The count, then one bit each, and what a grant sets lies together.
        assert_eq!(PARTS_LENT, READONLY_COUNT_MASK + 1);
        assert_eq!(EXCLUSIVE_ACTIVE, PARTS_LENT << 1);
        assert_eq!(GRANTS_MASK, (EXCLUSIVE_ACTIVE << 1) - 1);
        assert_eq!(PENDING_EXTERNAL, GRANTS_MASK + 1);
        assert_eq!(WATCHED, PENDING_EXTERNAL << 1);
        let mut states = vec![OREC_UNLOCKED, OREC_TX_LOCKED, OREC_GRANTED, OREC_LENT];
        for state in &states {
            assert_eq!(state & !OREC_STATE_MASK, 0);
        }
        states.sort_unstable();
        states.dedup();
        assert_eq!(states.len(), 4, "orec states are distinct");
    }

    #[test]
    fn actor_layouts_are_dense() {
        distinct(
            &[actor_reference::ACTOR, actor_reference::NAME],
            actor_reference::SLOT_COUNT,
        );
        distinct(
            &[
                session_marks::REGION_COUNT,
                session_marks::NEXT_TAG,
                session_marks::ACTOR_SLOTS,
                session_marks::FOOTPRINT_COUNT,
            ],
            session_marks::SLOT_COUNT,
        );
        distinct(
            &[
                actor_control::ACTOR,
                actor_control::PRINCIPAL,
                actor_control::REFERENCE,
            ],
            actor_control::SLOT_COUNT,
        );
        distinct(
            &[
                actor_message::SELECTOR,
                actor_message::ARGUMENTS,
                actor_message::KIND,
                actor_message::SENDER,
            ],
            actor_message::SLOT_COUNT,
        );
        distinct(
            &[
                actor_failure_report::ACTOR,
                actor_failure_report::SELECTOR,
                actor_failure_report::KIND,
                actor_failure_report::DESCRIPTION,
            ],
            actor_failure_report::SLOT_COUNT,
        );
        distinct(
            &[
                actor_spec::NAME,
                actor_spec::CAPACITY,
                actor_spec::ADMISSION,
                actor_spec::POOL,
                actor_spec::PRIORITY,
                actor_spec::REPORTER,
                actor_spec::ARGUMENTS,
            ],
            actor_spec::SLOT_COUNT,
        );
        use actor_table_entry::*;
        distinct(
            &[
                REFERENCE,
                BEHAVIOUR,
                REGION_TAGS,
                STATE,
                CAPACITY,
                ADMISSION,
                POOL,
                BAND,
                NAME,
                REPORTER,
                ENVIRONMENT,
            ],
            SLOT_COUNT,
        );
    }

    #[test]
    fn layout_version_3_adds_the_actors() {
        const { assert!(RUNTIME_LAYOUT_VERSION >= 3) };
        assert_eq!(well_known_classes::ACTOR_SPEC, 59);
    }

    #[test]
    fn layout_version_4_frees_actor_records() {
        // ADR-017 amendment "M4 slice 0": the reference keeps its id and its name only, and the
        // session marks carry the actor table's slots.
        const { assert!(RUNTIME_LAYOUT_VERSION >= 4) };
        assert_eq!(actor_reference::SLOT_COUNT, 2);
        assert_eq!(session_marks::ACTOR_SLOTS, 2);
        assert_eq!(actor_table_entry::SLOT_COUNT, 11);
    }

    #[test]
    fn layout_version_6_drops_the_redelegation_depth() {
        // ADR-018 A9.3–A9.4 (slice A9): the depth slots now hold a request's mode and a lease
        // handle's kind, and the depth's exception class is no longer well known.
        const { assert!(RUNTIME_LAYOUT_VERSION >= 6) };
        assert_eq!(allocation_request::MODE, 2);
        assert_eq!(allocation_lease::KIND, 4);
    }

    #[test]
    fn layout_version_7_adds_transactions() {
        // ADR-019 A.2 (slice M5.0): every binding carries the inline orec of its VALUE (D.1's
        // fallback, WS-T2.0), which starts Unlocked(0); a TransactionFailure is the exception
        // prefix, then its five fields; a SharedRegion is four runtime-protected slots; the
        // well-known classes 73-75 follow ScopeStateError.
        const { assert!(RUNTIME_LAYOUT_VERSION >= 7) };
        assert_eq!(
            well_known_classes::TRANSACTION_FAILURE,
            well_known_classes::SCOPE_STATE_ERROR + 1
        );
        distinct(
            &[
                global_binding::KEY,
                global_binding::VALUE,
                global_binding::OREC,
            ],
            global_binding::SLOT_COUNT,
        );
        assert_eq!(global_binding::OREC, global_binding::VALUE + 1);
        assert_eq!(
            global_binding::OREC_UNLOCKED_ZERO,
            0,
            "Unlocked(0) is the SmallInteger 0"
        );
        use transaction_failure as tf;
        distinct(
            &[
                tf::MESSAGE_TEXT,
                tf::SIGNAL_CONTEXT,
                tf::CAUSE,
                tf::LAPSED_OFFER,
                tf::DESCRIPTION,
                tf::TAG,
                tf::REASON,
                tf::MINIMAL,
                tf::ORIGIN,
            ],
            tf::SLOT_COUNT,
        );
        assert_eq!(
            [
                tf::MESSAGE_TEXT,
                tf::SIGNAL_CONTEXT,
                tf::CAUSE,
                tf::LAPSED_OFFER
            ],
            [
                exception_object::MESSAGE_TEXT,
                exception_object::SIGNAL_CONTEXT,
                exception_object::CAUSE,
                exception_object::LAPSED_OFFER
            ],
            "the exception prefix"
        );
        assert_eq!(tf::DESCRIPTION, exception_object::SLOT_COUNT);
        distinct(
            &[
                shared_region::REGION,
                shared_region::DESCRIPTOR,
                shared_region::MANAGER,
                shared_region::CONTROL,
            ],
            shared_region::SLOT_COUNT,
        );
    }

    #[test]
    fn layout_version_8_pairs_the_declarations_record() {
        // ADR-021 F.1 (slice M7.0): the metaclass's declarations record holds `{ name. form }`
        // pairs in the slot the `var` Symbols occupied; nothing else moved — the class object
        // keeps its sixteen slots and the well-known classes their 76 positions (more since layout 14).
        const { assert!(RUNTIME_LAYOUT_VERSION >= 8) };
        assert_eq!(
            class_object::CLASS_SIDE_DECLARATIONS,
            class_object::CLASS_VARIABLES
        );
        assert_eq!(class_object::SLOT_COUNT, 16);
    }

    #[test]
    fn layout_version_10_gives_the_weak_format_its_policy_and_moves_nothing() {
        // ADR-023 B.2, D.2 (slice WS-W2.1): kind 4 keeps its number and its every-slot-an-oop
        // body, its meaning the collector's weak policy; no slot index, object size, header bit or
        // well-known class moved.
        const { assert!(RUNTIME_LAYOUT_VERSION >= 10) };
        assert_eq!(Format::Weak as u8, 4);
        assert!(Format::Weak.holds_oops());
        assert_eq!(Format::from_kind(4), Some(Format::Weak));
        // ADR-023 D.1, D.2 (slice WS-W2.2): kind 5, the ephemeron, shares the version; a class's
        // FORMAT slot records it as it records the others.
        assert_eq!(Format::Ephemeron as u8, 5);
        assert!(Format::Ephemeron.holds_oops());
        assert_eq!(Format::from_kind(5), Some(Format::Ephemeron));
        assert_eq!(
            class_object::decode(class_object::encode(Format::Ephemeron, 2)),
            Some((Format::Ephemeron, 2))
        );
        assert_eq!(class_object::SLOT_COUNT, 16);
    }

    #[test]
    fn layout_version_15_adds_the_stand_in_and_the_third_root() {
        // ADR-T01 D.1 (T10; slice tessera-hood-standin): H0 bit 6 marks a stand-in, whose body is
        // the OID then the big-endian timeline; the well-known classes 80-81 are appended.
        const { assert!(RUNTIME_LAYOUT_VERSION >= 15) };
        assert_eq!(crate::Header0::REMOTE, 1 << 6);
        assert_eq!(
            (stand_in::OID, stand_in::TIMELINE, stand_in::SIZE),
            (
                0,
                stand_in::OID_SIZE,
                stand_in::OID_SIZE + stand_in::TIMELINE_SIZE
            )
        );
        assert_eq!(stand_in::SIZE, 24);
        assert_eq!(
            (
                well_known_classes::REMOTE_OBJECT,
                well_known_classes::REMOTE_STAND_IN,
                well_known_classes::COUNT
            ),
            (80, 81, 83)
        );
        assert_eq!(
            well_known_classes::NAMES[well_known_classes::REMOTE_OBJECT],
            "RemoteObject"
        );
        assert_eq!(
            well_known_classes::NAMES[well_known_classes::REMOTE_STAND_IN],
            "RemoteStandIn"
        );
        // TESSERA edition 18 R5.4: the OID's last four bytes, big-endian, modulo 2^30.
        let mut oid = [0u8; stand_in::OID_SIZE];
        oid[12..].copy_from_slice(&[0xC1, 0x02, 0x03, 0x04]);
        assert_eq!(stand_in::oid_hash(&oid), 0x0102_0304);
        oid[12..].copy_from_slice(&[0xFF; 4]);
        assert_eq!(stand_in::oid_hash(&oid), (1 << 30) - 1);
    }

    #[test]
    fn layout_version_11_takes_bit_7_for_resized_objects_and_moves_nothing() {
        // D205 (slice WS-PF6): H0 bit 7 is RESIZED; no slot index, object size, format kind or
        // well-known class moved.
        const { assert!(RUNTIME_LAYOUT_VERSION >= 11) };
        assert_eq!(crate::Header0::RESIZED, 1 << 7);
        assert_eq!(class_object::SLOT_COUNT, 16);
    }

    #[test]
    fn layout_version_14_appends_the_class_of_array_literals_and_moves_nothing() {
        // ADR-042 B: one position after the others; no format kind.
        const { assert!(RUNTIME_LAYOUT_VERSION >= 14) };
        assert_eq!(
            well_known_classes::LITERAL_ARRAY,
            well_known_classes::SHARED_REGION + 1
        );
        assert_eq!(class_object::SLOT_COUNT, 16);
    }

    #[test]
    fn layout_version_16_appends_what_the_ranges_of_a_shared_storage_need() {
        // §4.14.1: slots at the end of what is there, and nothing else moves. A control's list of
        // registrations lies where a region's control has its own, for the code that both share.
        const { assert!(RUNTIME_LAYOUT_VERSION >= 16) };
        assert_eq!(
            [
                footprint_descriptor_object::COVERED,
                footprint_descriptor_object::READABLE_SLOTS,
                footprint_descriptor_object::SLOT_COUNT
            ],
            [8, 8, 9]
        );
        assert_eq!(
            [
                shared_storage_control::FOOTPRINTS,
                shared_storage_control::FOOTPRINT_COUNT,
                shared_storage_control::SLOT_COUNT
            ],
            [
                region_control_object::FOOTPRINTS,
                region_control_object::FOOTPRINT_COUNT,
                4
            ]
        );
        assert_eq!(
            [session_marks::FOOTPRINT_COUNT, session_marks::SLOT_COUNT],
            [3, 4]
        );
    }

    #[test]
    fn layout_version_18_parts_an_activations_environment_from_the_view_of_it() {
        // Foundation §28.1: a class for the environment, two slots fewer before the variables, and a view
        // without a slot that could hold anything of the activation's.
        const { assert!(RUNTIME_LAYOUT_VERSION >= 18) };
        assert_eq!(well_known_classes::VARIABLE_ENVIRONMENT, 82);
        assert_eq!(environment::NAMED_SLOTS, 8);
        assert_eq!(context::SLOT_COUNT, 5);
    }

    #[test]
    fn layout_version_14_appends_what_restart_offers_need() {
        // ADR-041 M: three positions; slots only at the end of what is there, but for `Exception`,
        // whose new slot moves those of its subclasses.
        const { assert!(RUNTIME_LAYOUT_VERSION >= 14) };
        assert_eq!(
            [
                well_known_classes::OFFER_DESCRIPTION,
                well_known_classes::LIVE_OFFER,
                well_known_classes::ANSWER_PLAN
            ],
            [77, 78, 79]
        );
        assert_eq!(
            exception_object::LAPSED_OFFER,
            exception_object::CAUSE + 1,
            "after the cause"
        );
        assert_eq!(
            exception_object::SLOT_COUNT,
            exception_object::LAPSED_OFFER + 1
        );
        assert_eq!(
            failure_description::LAPSED_OFFER,
            failure_description::ORIGIN + 1
        );
        assert_eq!(
            exception_escape_schema::RESUMPTION,
            exception_escape_schema::CAUSAL_LIMIT + 1
        );
        // The answering direction takes the encoder's kinds but for the projections, and names the
        // reference for what it must be there (§19.12.2).
        for kind in exception_escape_schema::ANSWER_KINDS {
            assert_eq!(
                exception_escape_schema::REPRESENTATION_KINDS.contains(&kind),
                kind != "admissibleReference",
                "{kind}"
            );
        }
    }

    #[test]
    fn restart_offer_layouts_are_dense() {
        use answer_plan_row as row;
        use offer_description as od;
        use offered_restart as or;
        distinct(
            &[
                od::IDENTITY,
                od::SUMMARY,
                od::ROWS,
                od::ORIGIN,
                od::POSITION,
                od::DISPOSITION,
                od::AT_ABORT_BOUNDARY,
                od::TRUNCATED,
            ],
            od::SLOT_COUNT,
        );
        distinct(
            &[or::NAME, or::REPORT, or::DECLARATION, or::STANDARD],
            or::LENGTH,
        );
        distinct(
            &[
                live_offer::RECORD,
                live_offer::DESCRIPTION,
                live_offer::OWNER,
            ],
            live_offer::SLOT_COUNT,
        );
        distinct(&[answer_plan::ROWS], answer_plan::SLOT_COUNT);
        distinct(
            &[
                row::SELECTOR_KIND,
                row::SELECTOR,
                row::RESTART,
                row::ARGUMENTS,
                row::BOUND,
            ],
            row::LENGTH,
        );
    }

    #[test]
    fn layout_version_12_hashes_the_symbol_table_and_counts_its_tombstones() {
        // ADR-038 B (slice WS-S1): special object 5 gains TOMBSTONES after its two slots, whose
        // places stay; its SYMBOLS array is hashed, a tombstone the SmallInteger 0. No header bit,
        // class object slot or well-known class moved.
        const { assert!(RUNTIME_LAYOUT_VERSION >= 12) };
        assert_eq!(
            [
                symbol_table::SYMBOLS,
                symbol_table::SIZE,
                symbol_table::TOMBSTONES,
                symbol_table::SLOT_COUNT,
                special_objects::SYMBOL_TABLE,
            ],
            [0, 1, 2, 3, 5]
        );
        assert_eq!(symbol_table::TOMBSTONE, 0);
        assert_eq!(class_object::SLOT_COUNT, 16);
    }

    #[test]
    fn layout_version_9_adds_the_ascii_kind_and_moves_nothing() {
        // ADR-021 E.4 b (slice WS-A11.3): FORMAT kind 33 is `variableByteAscii`, read as `Bytes`;
        // no slot index, object size or well-known class moved.
        const { assert!(RUNTIME_LAYOUT_VERSION >= 9) };
        assert_eq!(Format::BYTES_ASCII_KIND, 33);
        assert_eq!(
            crate::Header0::from_raw(u64::from(Format::BYTES_ASCII_KIND) << 8).format(),
            Some(Format::Bytes)
        );
        assert_eq!(class_object::SLOT_COUNT, 16);
    }

    #[test]
    fn layout_version_5_adds_structured_execution() {
        // ADR-018 A.1–A.2 (slice M4.0): the origin of a packed outcome moves into an ORIGIN slot
        // beside every outcome slot that can hold one, and the scoped result shares the
        // future's first four slots so that settlement's publication serves both.
        const { assert!(RUNTIME_LAYOUT_VERSION >= 5) };
        assert_eq!(
            (future_object::ORIGIN, future_object::KIND),
            (3, 4),
            "KIND moves to slot 4"
        );
        assert_eq!(
            [
                scoped_result::CHILD,
                scoped_result::STATE,
                scoped_result::OUTCOME,
                scoped_result::ORIGIN
            ],
            [
                future_object::CHILD,
                future_object::STATE,
                future_object::OUTCOME,
                future_object::ORIGIN
            ]
        );
        assert_eq!(transfer_receiver::ORIGIN, transfer_receiver::RESULT + 1);
        assert_eq!(
            footprint_descriptor_object::LEASE,
            footprint_descriptor_object::FOOTPRINT_ID + 1
        );
        assert_eq!(
            footprint_descriptor_object::SLOT_COUNT,
            footprint_descriptor_object::NAMED_SLOTS + 3
        );
        assert_eq!(
            [
                structured_failure::MESSAGE_TEXT,
                structured_failure::SIGNAL_CONTEXT,
                structured_failure::CAUSE,
                structured_failure::LAPSED_OFFER
            ],
            [
                exception_object::MESSAGE_TEXT,
                exception_object::SIGNAL_CONTEXT,
                exception_object::CAUSE,
                exception_object::LAPSED_OFFER
            ],
            "the exception prefix"
        );
        assert_eq!(structured_failure::KIND, exception_object::SLOT_COUNT);
    }

    #[test]
    fn structured_layouts_are_dense() {
        use structured_failure as sf;
        distinct(
            &[
                task_scope::SCOPE,
                task_scope::OWNER,
                task_scope::STATE,
                task_scope::RECORDED,
                task_scope::FAILURES,
                task_scope::DELIVERED,
            ],
            task_scope::SLOT_COUNT,
        );
        distinct(
            &[
                scoped_result::CHILD,
                scoped_result::STATE,
                scoped_result::OUTCOME,
                scoped_result::ORIGIN,
                scoped_result::SCOPE,
                scoped_result::POSITION,
                scoped_result::OWNER,
            ],
            scoped_result::SLOT_COUNT,
        );
        distinct(
            &[
                child_authority::HOLDER,
                child_authority::BORROWS,
                child_authority::ALLOCATIONS,
                child_authority::NAMES,
            ],
            child_authority::SLOT_COUNT,
        );
        distinct(
            &[
                borrow_lease::LEASE,
                borrow_lease::HOLDER,
                borrow_lease::FOOTPRINT,
                borrow_lease::MODE,
                borrow_lease::STATE,
            ],
            borrow_lease::SLOT_COUNT,
        );
        distinct(
            &[
                allocation_lease::LEASE,
                allocation_lease::HOLDER,
                allocation_lease::DESTINATION,
                allocation_lease::NAME,
                allocation_lease::KIND,
                allocation_lease::STATE,
            ],
            allocation_lease::SLOT_COUNT,
        );
        distinct(
            &[
                borrow_request::MODE,
                borrow_request::FOOTPRINT,
                borrow_request::DELEGATION,
                borrow_request::ASSIGNMENT,
                borrow_request::KEY,
            ],
            borrow_request::SLOT_COUNT,
        );
        distinct(
            &[
                allocation_request::DESTINATION,
                allocation_request::NAME,
                allocation_request::MODE,
                allocation_request::QUOTA,
                allocation_request::SOURCE,
            ],
            allocation_request::SLOT_COUNT,
        );
        distinct(
            &[
                sf::MESSAGE_TEXT,
                sf::SIGNAL_CONTEXT,
                sf::CAUSE,
                sf::LAPSED_OFFER,
                sf::KIND,
                sf::FAILURES,
                sf::POSITIONS,
                sf::OPERATION_FAILURES,
                sf::OMITTED,
                sf::TRUNCATED,
                sf::CANCELLATION,
                sf::BODY_FAILURE,
            ],
            sf::SLOT_COUNT,
        );
    }

    #[test]
    fn layout_version_3_adds_the_export_projection_slot() {
        const { assert!(RUNTIME_LAYOUT_VERSION >= 3) };
        // Version 2: the cause and the band.
        assert_eq!(
            exception_object::CAUSE,
            exception_object::SIGNAL_CONTEXT + 1
        );
        assert_eq!(process_object::BAND, 2);
        // Version 3 (ADR-016): the projection slot is appended after the fifteen of version 2.
        assert_eq!(class_object::EXPORT_PROJECTION, class_object::DOMAIN + 1);
        assert_eq!(class_object::SLOT_COUNT, 16);
    }

    #[test]
    fn escape_schema_slots_are_dense() {
        use exception_escape_schema::*;
        distinct(
            &[
                EXCEPTION_CLASS,
                TAG_NAME,
                VERSION,
                DELIVERY,
                FIELDS,
                OMISSIONS,
                CAUSAL_LIMIT,
                RESUMPTION,
                SUMMARY,
            ],
            SLOT_COUNT,
        );
    }

    #[test]
    fn the_slots_of_an_activations_objects_are_dense() {
        {
            use environment::*;
            distinct(
                &[
                    PROCESS, CODE, OUTER, HOME, FRAME_ID, GENERATION, RECEIVER, VIEW,
                ],
                NAMED_SLOTS,
            );
        }
        use context::*;
        distinct(&[PROCESS, CODE, PC, FRAME_ID, GENERATION], SLOT_COUNT);
    }
}
