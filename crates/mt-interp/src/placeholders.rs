//! Slot indices the interpreter reads or writes, aliased from `mt_core::layout` (the single
//! source of truth shared with the image builder) under the names this crate was written
//! against, plus the global names it resolves at start-up.
//!
//! The modules marked **interface request** define slots `mt_core::layout` does not have yet:
//! they follow the corpus class headers (`#instVars` order) and `crates/mt-boot/src/lower.rs`,
//! and move to `mt_core::layout` with the coordinator.

use mt_core::layout;

/// `Exception` instances (`corpus/Kernel-Exceptions/Exception.class.st`).
pub mod exception_object {
    /// `messageText`: a String or `nil`.
    pub const PLACEHOLDER_MESSAGE_TEXT: usize = super::layout::exception_object::MESSAGE_TEXT;
    /// `signalContext`: the `Context` of the activation that sent `signal`.
    pub const PLACEHOLDER_SIGNAL_CONTEXT: usize = super::layout::exception_object::SIGNAL_CONTEXT;
}

/// `IndependentFailure` instances (`corpus/Kernel-Concurrency/IndependentFailure.class.st`:
/// `Exception`'s slots then `failureDescription`). **Interface request.**
pub mod independent_failure {
    /// `failureDescription`: the `FailureDescription` (or the slice-1 stand-in, the failing
    /// exception's class object).
    pub const PLACEHOLDER_FAILURE_DESCRIPTION: usize = super::layout::exception_object::SLOT_COUNT;
}

/// `Message` instances (`corpus/Kernel-Objects/Message.class.st`).
pub mod message_object {
    /// The selector Symbol.
    pub const PLACEHOLDER_SELECTOR: usize = super::layout::message_object::SELECTOR;
    /// The Array of arguments.
    pub const PLACEHOLDER_ARGUMENTS: usize = super::layout::message_object::ARGUMENTS;
    /// Number of named slots.
    pub const PLACEHOLDER_SLOT_COUNT: usize = super::layout::message_object::SLOT_COUNT;
}

/// The primitive declaration in `mt_bytecode::layout::method::PRIMITIVE`.
pub mod primitive_declaration {
    /// The primitive name Symbol.
    pub const PLACEHOLDER_NAME: usize = super::layout::primitive_declaration::NAME;
    /// The module Symbol or `nil`.
    pub const PLACEHOLDER_MODULE: usize = super::layout::primitive_declaration::MODULE;
    /// The effect-category Symbol.
    pub const PLACEHOLDER_EFFECT: usize = super::layout::primitive_declaration::EFFECT;
    /// SmallInteger slot index of the `error:` temporary, or `nil`.
    pub const PLACEHOLDER_ERROR_VARIABLE: usize =
        super::layout::primitive_declaration::ERROR_VARIABLE;
}

/// A pragma entry in `mt_bytecode::layout::method::PRAGMAS`.
pub mod pragma_object {
    /// The pragma selector Symbol.
    pub const PLACEHOLDER_SELECTOR: usize = super::layout::pragma_object::SELECTOR;
    /// The Array of literal arguments.
    pub const PLACEHOLDER_ARGUMENTS: usize = super::layout::pragma_object::ARGUMENTS;
}

/// `OwnedRegion` instances (`corpus/Kernel-Ownership/OwnedRegion.class.st`).
pub mod owned_region_object {
    /// The `RegionDescriptor`.
    pub const PLACEHOLDER_DESCRIPTOR: usize = super::layout::owned_region_object::DESCRIPTOR;
    /// The `RegionControl`.
    pub const PLACEHOLDER_CONTROL: usize = super::layout::owned_region_object::CONTROL;
}

/// `RegionDescriptor` instances.
pub mod region_descriptor_object {
    /// SmallInteger: the region id.
    pub const PLACEHOLDER_REGION_ID: usize = super::layout::region_descriptor_object::REGION_ID;
}

/// `RegionControl` instances: runtime-protected indexed slots. **Interface request**: slots 2
/// and 3 (the region's registration list, §4.13) are new in M1c slice 2.
pub mod region_control_object {
    /// SmallInteger: the region id.
    pub const PLACEHOLDER_REGION_ID: usize = super::layout::region_control_object::REGION_ID;
    /// The `RegionDescriptor` of the region (for `regionControlDescriptor`).
    pub const PLACEHOLDER_DESCRIPTOR: usize = super::layout::region_control_object::DESCRIPTOR;
    /// Array of the `FootprintDescriptor`s registered in the region, in registration order
    /// (invalid ones included; validity lives in the authority tables).
    pub const PLACEHOLDER_FOOTPRINTS: usize = super::layout::region_control_object::FOOTPRINTS;
    /// SmallInteger: number of registrations in [`PLACEHOLDER_FOOTPRINTS`].
    pub const PLACEHOLDER_FOOTPRINT_COUNT: usize =
        super::layout::region_control_object::FOOTPRINT_COUNT;
    /// Number of indexed slots the runtime gives a control.
    pub const PLACEHOLDER_SLOT_COUNT: usize = super::layout::region_control_object::SLOT_COUNT;
}

/// `FootprintDescriptor` instances (`corpus/Kernel-Ownership/FootprintDescriptor.class.st`:
/// `#instVars : [ 'kind', 'region', 'target', 'first', 'length', 'parts' ]`), plus three hidden
/// indexed slots: the footprint id, since layout version 5 the issuing allocation lease of
/// a temporary footprint (ADR-018 A.2), and since 16 the shared storage of a footprint of one.
/// **Interface request.**
pub mod footprint_descriptor_object {
    /// Symbol `#range`, `#subregion` or `#union`.
    pub const PLACEHOLDER_KIND: usize = super::layout::footprint_descriptor_object::KIND;
    /// The `RegionDescriptor` of the region.
    pub const PLACEHOLDER_REGION: usize = super::layout::footprint_descriptor_object::REGION;
    /// The target object of a range, else `nil`.
    pub const PLACEHOLDER_TARGET: usize = super::layout::footprint_descriptor_object::TARGET;
    /// SmallInteger: first logical slot (1-based) of a range, else `nil`.
    pub const PLACEHOLDER_FIRST: usize = super::layout::footprint_descriptor_object::FIRST;
    /// SmallInteger: number of slots of a range, else `nil`.
    pub const PLACEHOLDER_LENGTH: usize = super::layout::footprint_descriptor_object::LENGTH;
    /// Array: the members of a subregion or the parts of a union, else `nil`.
    pub const PLACEHOLDER_PARTS: usize = super::layout::footprint_descriptor_object::PARTS;
    /// Number of named slots.
    pub const PLACEHOLDER_NAMED_SLOTS: usize =
        super::layout::footprint_descriptor_object::NAMED_SLOTS;
    /// Indexed slot 0: SmallInteger `FootprintId`.
    pub const PLACEHOLDER_FOOTPRINT_ID: usize =
        super::layout::footprint_descriptor_object::FOOTPRINT_ID;
    /// Indexed slot 1: the packed `LeaseIdx` of a temporary footprint's issuing lease, or `nil`.
    pub const PLACEHOLDER_LEASE: usize = super::layout::footprint_descriptor_object::LEASE;
    /// Indexed slot 2, which reflection does not show: the shared storage's object, or `nil`.
    pub const PLACEHOLDER_COVERED: usize = super::layout::footprint_descriptor_object::COVERED;
    /// Number of slots the runtime gives a descriptor.
    pub const PLACEHOLDER_SLOT_COUNT: usize =
        super::layout::footprint_descriptor_object::SLOT_COUNT;
}

/// `StringBuilder` instances (`corpus/Kernel-Text/StringBuilder.class.st`: `#instVars : [
/// 'buffer', 'byteCount', 'characterCount' ]`). **Interface request.**
pub mod string_builder_object {
    /// The `ByteBuffer` holding UTF-8 bytes; replaced by a larger one when full.
    pub const PLACEHOLDER_BUFFER: usize = super::layout::string_builder_object::BUFFER;
    /// SmallInteger: bytes in use.
    pub const PLACEHOLDER_BYTE_COUNT: usize = super::layout::string_builder_object::BYTE_COUNT;
    /// SmallInteger: characters appended.
    pub const PLACEHOLDER_CHARACTER_COUNT: usize =
        super::layout::string_builder_object::CHARACTER_COUNT;
}

/// `CaptureManifest` instances as the image builder lowers them (`crates/mt-boot/src/lower.rs`;
/// corpus `#instVars : [ 'immutableBindings', 'mutableCells', 'referencesSelf',
/// 'homeDescriptor', 'nestedDependencies', 'hasNonLocalReturn' ]`). **Interface request.**
pub mod capture_manifest_object {
    /// Array of [`super::manifest_entry`] triples for the immutable bindings.
    pub const PLACEHOLDER_IMMUTABLE_BINDINGS: usize =
        super::layout::capture_manifest_object::IMMUTABLE_BINDINGS;
    /// Array of [`super::manifest_entry`] triples for the mutable cells.
    pub const PLACEHOLDER_MUTABLE_CELLS: usize =
        super::layout::capture_manifest_object::MUTABLE_CELLS;
    /// Boolean: whether the block (or a nested one) references `self`.
    pub const PLACEHOLDER_REFERENCES_SELF: usize =
        super::layout::capture_manifest_object::REFERENCES_SELF;
    /// The home descriptor Array.
    pub const PLACEHOLDER_HOME_DESCRIPTOR: usize =
        super::layout::capture_manifest_object::HOME_DESCRIPTOR;
    /// Array of the nested blocks' manifests.
    pub const PLACEHOLDER_NESTED_DEPENDENCIES: usize =
        super::layout::capture_manifest_object::NESTED_DEPENDENCIES;
    /// Boolean: whether a `^` occurs lexically in the block or a nested one.
    pub const PLACEHOLDER_HAS_NON_LOCAL_RETURN: usize =
        super::layout::capture_manifest_object::HAS_NON_LOCAL_RETURN;
}

/// One entry of a manifest: a 3-slot Array.
pub mod manifest_entry {
    /// The binding's name Symbol.
    pub const PLACEHOLDER_NAME: usize = super::layout::manifest_entry::NAME;
    /// SmallInteger: scopes out from the block (1 = the enclosing scope).
    pub const PLACEHOLDER_LEVEL: usize = super::layout::manifest_entry::LEVEL;
    /// SmallInteger: temporary slot in that scope.
    pub const PLACEHOLDER_INDEX: usize = super::layout::manifest_entry::INDEX;
    /// Slots per entry.
    pub const PLACEHOLDER_SLOT_COUNT: usize = super::layout::manifest_entry::SLOT_COUNT;
}

/// `SafeCallable` objects: `mt_core::layout::safe_callable` plus one runtime-protected slot
/// for the capture names (`safeCallableCaptureNames`, §6.9.7). **Interface request** for slot 4.
pub mod safe_callable_object {
    /// Array of Symbols: the names of the template's captures, in template order.
    pub const PLACEHOLDER_CAPTURE_NAMES: usize = super::layout::safe_callable::CAPTURE_NAMES;
    /// Number of slots the runtime gives a safe callable.
    pub const PLACEHOLDER_SLOT_COUNT: usize = super::layout::safe_callable::SLOT_COUNT;
}

/// `Association` values.
pub mod association_object {
    /// The key.
    pub const PLACEHOLDER_KEY: usize = super::layout::association_object::KEY;
    /// The value.
    pub const PLACEHOLDER_VALUE: usize = super::layout::association_object::VALUE;
    /// Number of fields.
    pub const PLACEHOLDER_SLOT_COUNT: usize = super::layout::association_object::SLOT_COUNT;
}

/// The capture template of a `SafeCallable` (`mt_core::layout::safe_callable_template`).
pub mod safe_callable_template {
    /// Entries per captured binding.
    pub const PLACEHOLDER_STRIDE: usize = super::layout::safe_callable_template::STRIDE;
}

/// Globals the interpreter resolves by name because they are not well-known classes.
pub mod global_names {
    /// Class of `OwnedRegion control`.
    pub const REGION_CONTROL: &str = "RegionControl";
    /// The class of a unit's argument in a message (§15.11.2).
    pub const TRANSFER_ARGUMENT: &str = "TransferArgument";
    /// Class of `OwnedRegion descriptor`.
    pub const REGION_DESCRIPTOR: &str = "RegionDescriptor";
    /// The class whose class side selects allocation domains (`select:during:`; §4.12.2).
    pub const ALLOCATION_DOMAIN: &str = "AllocationDomain";
    /// Class of the registration descriptors (§4.13).
    pub const FOOTPRINT_DESCRIPTOR: &str = "FootprintDescriptor";
    /// Value class used by `methodPragmas`.
    pub const ASSOCIATION: &str = "Association";
    /// Class used by `behaviorMethodDictionary`.
    pub const IDENTITY_DICTIONARY: &str = "IdentityDictionary";
    /// The abstract root of value classes (`valueClassDeclare` superclass).
    pub const VALUE_OBJECT: &str = "ValueObject";
    /// Signalled by what §28.1 rejects of a context, and by a read of an activation that has ended.
    pub const INVALID_CONTEXT_OPERATION: &str = "InvalidContextOperation";
    /// Signalled before effect by a raw operation on a protected runtime object or its class (§28.2).
    pub const PROTECTED_OBJECT_ERROR: &str = "ProtectedObjectError";
    /// Signalled by `behaviorInstallMethod` for protected selectors of value classes.
    pub const PROTECTED_SEMANTICS_ERROR: &str = "ProtectedSemanticsError";
    /// Signalled where no value is made of what a program has given (§1.9.1).
    pub const VALUE_CONSTRUCTION_ERROR: &str = "ValueConstructionError";
    /// What a send that has no answer signals: `~=` where `=` answered no Boolean (§1.7.4).
    pub const ERROR: &str = "Error";
    /// Signalled before effect by primitives forbidden in a transaction (ADR-006 hook 9).
    pub const TRANSACTION_EFFECT_ERROR: &str = "TransactionEffectError";
    /// Signalled before effect by an access to an instance variable that a change of its class has
    /// removed (§28.3).
    pub const FIELD_REMOVED: &str = "FieldRemoved";
    /// Signalled by resuming an exception reconstructed at an abort boundary (ADR-019 A.2, L.5;
    /// §18.3).
    pub const TRANSACTION_BOUNDARY_ERROR: &str = "TransactionBoundaryError";
    /// Signalled by structural operations on a sealed region (§4.17.1).
    pub const REGION_SEALED: &str = "RegionSealed";
    /// An incompatible live grant (§4.11.4; ADR-018 C.8).
    pub const BORROW_CONFLICT: &str = "BorrowConflict";
    /// Signalled by `scheduleInstall` for an unusable script and by a checkpoint reached out of
    /// script (ADR-011 A.1).
    pub const INVALID_SCHEDULE: &str = "InvalidSchedule";
    /// Signalled by `faultInject` for an unknown point, class or operation symbol (ADR-011 C.4).
    pub const INVALID_ARGUMENT: &str = "InvalidArgument";
    /// Signalled by `classReshape` where another change of a layout came first (§28.3).
    pub const CODE_CHANGE_CONFLICT: &str = "CodeChangeConflict";
    /// Signalled by `classDefine` and `classUpdate` for a definition refused before effect
    /// (ADR-021 C.3; §1.7.1's `InvalidDeclaration`, which `valueClassDeclare`'s body signals).
    pub const INVALID_DECLARATION: &str = "InvalidDeclaration";
    /// Signalled by `offerAnswer` for a restart that the offer does not list, or arguments that do
    /// not satisfy its declaration (§19.12.9).
    pub const INVALID_ANSWER: &str = "InvalidAnswer";
}
