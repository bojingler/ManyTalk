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
//! index is an image-format change: bump [`RUNTIME_LAYOUT_VERSION`] and amend ADR-005.

use crate::Format;

/// Version of the runtime object layouts, recorded in the image flags by the builder.
pub const RUNTIME_LAYOUT_VERSION: u16 = 1;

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
    /// Number of well-known classes.
    pub const COUNT: usize = 32;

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
    /// Array of [`super::global_binding`] objects for the class variables, or `nil`.
    pub const CLASS_VARIABLES: usize = 5;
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
    /// The `ValueDescriptor` object of a value class, or `nil`.
    pub const DESCRIPTOR: usize = 11;
    /// Array of direct subclasses, or `nil`.
    pub const SUBCLASSES: usize = 12;
    /// Symbol: the package name.
    pub const PACKAGE: usize = 13;
    /// Symbol naming the privileged equality domain (`#numeric`, `#text`, ...), or `nil`.
    pub const DOMAIN: usize = 14;
    /// Number of slots of a class object.
    pub const SLOT_COUNT: usize = 15;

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
}

/// The method dictionary of a class: two parallel arrays with spare capacity.
pub mod method_dictionary {
    /// Array of selector Symbols; entries beyond [`SIZE`] are `nil`.
    pub const SELECTORS: usize = 0;
    /// Array of `CompiledMethod` objects parallel to [`SELECTORS`].
    pub const METHODS: usize = 1;
    /// SmallInteger: number of entries in use.
    pub const SIZE: usize = 2;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 3;
}

/// A global or class-variable binding: the mutable cell that `pushGlobal` / `storeGlobal`
/// address through a binding literal.
pub mod global_binding {
    /// Symbol: the variable name.
    pub const KEY: usize = 0;
    /// The current value.
    pub const VALUE: usize = 1;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 2;
}

/// The table behind `Smalltalk` (`SystemDictionary` has no instance variables).
pub mod globals_table {
    /// Array of Symbols; entries beyond [`SIZE`] are `nil`.
    pub const KEYS: usize = 0;
    /// Array of [`super::global_binding`] objects parallel to [`KEYS`].
    pub const BINDINGS: usize = 1;
    /// SmallInteger: number of entries in use.
    pub const SIZE: usize = 2;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 3;
}

/// The symbol table: every interned Symbol exactly once, so that symbol identity is a word
/// comparison.
pub mod symbol_table {
    /// Array of Symbol values; entries beyond [`SIZE`] are `nil`.
    pub const SYMBOLS: usize = 0;
    /// SmallInteger: number of entries in use.
    pub const SIZE: usize = 1;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 2;
}

/// The application-visible `Process` object (§5.2, §8.11.7): an identity object whose runtime
/// record lives in `mt-process`, keyed by [`process_object::PID`].
pub mod process_object {
    /// SmallInteger: the logical process id.
    pub const PID: usize = 0;
    /// String naming the process, or `nil`.
    pub const NAME: usize = 1;
    /// Number of slots.
    pub const SLOT_COUNT: usize = 2;
}

/// A materialised frame (`thisContext`, or the defining context captured by a block). Frames
/// live on the process's logical stack until they are reified or captured; a materialised frame
/// keeps its arguments and temporaries in the indexed part of this object.
pub mod context {
    /// The owning `Process` object.
    pub const PROCESS: usize = 0;
    /// The sender context, or `nil` until materialised.
    pub const SENDER: usize = 1;
    /// The `CompiledMethod` or `CompiledBlock` being executed.
    pub const CODE: usize = 2;
    /// SmallInteger: the program counter.
    pub const PC: usize = 3;
    /// The receiver.
    pub const RECEIVER: usize = 4;
    /// The `BlockClosure` for a block context, else `nil`.
    pub const CLOSURE: usize = 5;
    /// The defining (outer) context of a block context, else `nil`.
    pub const OUTER: usize = 6;
    /// The home method context (non-local-return target); a method context's own oop.
    pub const HOME: usize = 7;
    /// SmallInteger: the frame id in the process's logical stack.
    pub const FRAME_ID: usize = 8;
    /// SmallInteger: the generation stamp; a stale stamp means the frame has returned
    /// (`CannotReturn`, §5.4).
    pub const GENERATION: usize = 9;
    /// Number of named slots; the indexed part holds `num_args + num_temps` slots.
    pub const NAMED_SLOTS: usize = 10;
}

/// A block closure: compiled code plus its defining context and receiver (ADR-005: closures
/// copy nothing; outer temporaries are reached through the context chain).
pub mod block_closure {
    /// The `CompiledBlock`.
    pub const COMPILED_BLOCK: usize = 0;
    /// The defining [`super::context`] object.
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
    /// Number of slots.
    pub const SLOT_COUNT: usize = 5;
}

/// `Exception` instances: the corpus `#instVars : [ 'messageText', 'signalContext' ]`
/// (`corpus/Kernel-Exceptions/Exception.class.st`); the runtime reads them when it reports an
/// unhandled exception and records the signal context.
pub mod exception_object {
    /// `messageText`: a String or `nil`.
    pub const MESSAGE_TEXT: usize = 0;
    /// `signalContext`: the `Context` of the activation that sent `signal`.
    pub const SIGNAL_CONTEXT: usize = 1;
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
/// environment is built from it on every invocation (§6.9.4).
pub mod safe_callable_template {
    /// Entries per captured binding.
    pub const STRIDE: usize = 3;
}

/// `FootprintDescriptor` instances (§4.13): the corpus `#instVars : [ 'kind', 'region', 'target',
/// 'first', 'length', 'parts' ]` plus one hidden indexed slot holding the runtime footprint id.
/// Read-only identity objects (tag 1) once filled.
pub mod footprint_descriptor_object {
    /// Symbol: `#range`, `#subregion` or `#union`.
    pub const KIND: usize = 0;
    /// The `RegionDescriptor` of the owning region.
    pub const REGION: usize = 1;
    /// The target object of a range, else `nil`.
    pub const TARGET: usize = 2;
    /// SmallInteger: 1-based first index of a range, else `nil`.
    pub const FIRST: usize = 3;
    /// SmallInteger: length of a range, else `nil`.
    pub const LENGTH: usize = 4;
    /// Array of part descriptors of a union, else `nil`.
    pub const PARTS: usize = 5;
    /// Number of named slots.
    pub const NAMED_SLOTS: usize = 6;
    /// Indexed slot 0 (absolute slot 6): SmallInteger runtime `FootprintId`.
    pub const FOOTPRINT_ID: usize = 6;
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

/// The format of the special-objects array and the other plain pointer objects of this module.
pub const POINTER_FORMAT: Format = Format::Pointers;

#[cfg(test)]
mod tests {
    use super::*;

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
            ],
            SLOT_COUNT,
        );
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
    fn context_slots_are_dense() {
        use context::*;
        distinct(
            &[
                PROCESS, SENDER, CODE, PC, RECEIVER, CLOSURE, OUTER, HOME, FRAME_ID, GENERATION,
            ],
            NAMED_SLOTS,
        );
    }
}
