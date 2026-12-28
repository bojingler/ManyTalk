//! Lowering a [`BootPlan`] into heap objects through an [`ImageBuilder`].
//!
//! This module fixes how every planned entity appears in the heap. The interpreter reads
//! exactly these layouts (through `mt_core::layout` and `mt_bytecode::layout`); anything not
//! fixed by those two modules is fixed here and recorded in ADR-005.
//!
//! # Class table
//!
//! Class records are defined in plan order (superclasses first) and then the metaclass
//! records in the same order: for `n` planned classes, class `k` has index `k` and its
//! metaclass index `n + k`. A class record carries the heap format of the Tonel shape
//! ([`heap_format`]), `Branch::Value` for `#value` and `#abstract` classes, the number of
//! named instance slots and the superclass index; a metaclass record is `Pointers`,
//! `Branch::Identity`, the class object's slot count, and its superclass is the superclass's
//! metaclass — for the root class the record of `Class` (or none without a `Class`). The
//! record's `name_symbol` is the class name, or `#'Foo class'` for a metaclass.
//! `ClassTable::set_immediates` names `SmallInteger`, `Character` and `SmallFloat` when the
//! corpus declares them with `#type : #immediate`.
//!
//! # Objects and their tags
//!
//! | Object | Class of the object | Format, length | H1 tag |
//! |---|---|---|---|
//! | `nil`, `true`, `false` | `UndefinedObject`, `True`, `False` | `Pointers`, 0 slots, value branch, completed | `VALUE` |
//! | Symbol, String, ByteArray, LargeInteger | the corpus class | `Bytes`, value branch, completed | `VALUE` |
//! | Float | `Float` | `Words`, 1 word (binary64 bits), completed | `VALUE` |
//! | class object | its metaclass | `Pointers`, `class_side` slots (≥ 15) | `RUNTIME` |
//! | metaclass object | `Metaclass` | `Pointers`, `Metaclass`'s instance slots (15) | `RUNTIME` |
//! | method dictionary and its two arrays | `Array` | `Pointers` | `RUNTIME` |
//! | `CompiledMethod`, `CompiledBlock` | the corpus class | `CompiledCode`, 11 header slots + literals | `RUNTIME` |
//! | bytecodes | `ByteArray` | `Bytes`, completed value | `VALUE` |
//! | TEMPS array and its pairs, PRAGMAS array and its pairs, PRIMITIVE declaration, block SOURCE span | `Array` | `Pointers` | `RUNTIME` |
//! | the argument Array of a pragma | `Array` | `Pointers`, identity branch | `VALUE` (read-only: the corpus reads it through `CompiledMethod >> pragmas`) |
//! | `CaptureManifest` and its arrays (entry triples, home descriptor, nested manifests) | `CaptureManifest` / `Array` | `Pointers`, identity branch | `VALUE` (read-only, set with `freeze` after filling) |
//! | literal `#( )` array (nested ones too) | `LiteralArray` | `Pointers`, value branch, completed (ADR-042) | `VALUE` |
//! | capture-plan literal (ADR-022 J row 3) and its two facet arrays | `CapturePlan` / `LiteralArray` | `Pointers`, 5 slots / `Pointers`, value branch, completed | `VALUE` |
//! | global binding, class-variable binding | `Array` (3 slots, `global_binding` layout: KEY, VALUE and the inline OREC `Unlocked(0)` since layout version 7, ADR-019 A.2) | `Pointers` | [`IMAGE_SHARED_TAG`] (tag 1 once the boot phase seals it, ADR-014) |
//! | globals table and its two arrays | `Array` | `Pointers` | [`IMAGE_SHARED_TAG`] |
//! | instances bound to `#globals` (`Processor`, `Smalltalk`, `Transcript`) | the named class | the class's format, named slots `nil` | [`IMAGE_SHARED_TAG`] |
//! | special-objects array, class-table array, well-known-classes array, special-selectors array, symbol table and its array, INSTANCE_VARIABLE_NAMES, CLASS_VARIABLES and SUBCLASSES arrays | `Array` | `Pointers` | `RUNTIME` (a metaclass's declarations record becomes tag 1 when its class side is sealed, ADR-014) |
//! | value descriptor and its three arrays (`mt_values::layout`) | `ValueDescriptor` / `Array` | `Pointers`, 6 slots | `VALUE` (`DESCRIPTOR_TAG`) |
//!
//! Every "`Array`" above is an ordinary identity `Array` instance: the corpus has no class
//! for these runtime structures and the interpreter addresses them by slot index only. Tag 1
//! (`Tag::VALUE`, alias `Tag::IMMUTABLE`) means "immutable contents": completed values carry
//! it, and so do the read-only identity objects above, whose BRANCH bit still says identity.
//!
//! # Boot order
//!
//! Class and metaclass records; `install_well_known_objects` (the completer is installed with
//! the core classes, `nil`/`true`/`false` are allocated as construction storage, `nil` is
//! installed); class and metaclass objects, each recorded in its class record before every
//! `#kind : #value` class is declared with its interned field, key and constraint Symbols
//! (`ValueCompleter::declare_value_class`; abstract classes are not declared); `nil`, `true`
//! and `false` complete against their descriptors; method dictionaries, bindings, methods,
//! globals, the special objects. Symbols, Strings and the other byte and word values
//! complete at creation because their domains are privileged.
//!
//! # Class and metaclass objects (`mt_core::layout::class_object`)
//!
//! A class object has `class_side.len()` slots: the sixteen runtime slots (fifteen before
//! runtime layout version 3), then the class-instance variables. SUPERCLASS is the
//! superclass's class object or `nil`;
//! FORMAT is `class_object::encode(heap format, instance layout length)`; NAME the class
//! Symbol; INSTANCE_VARIABLE_NAMES an Array of the Symbols of the slots this class adds;
//! CLASS_VARIABLES an Array (possibly empty) of binding objects for the class variables this
//! class declares; CATEGORY a Symbol or `nil`; COMMENT a String or `nil`; THIS_CLASS `nil`;
//! CLASS_INDEX the SmallInteger class index; KIND `KIND_IDENTITY` / `KIND_VALUE` /
//! `KIND_ABSTRACT`; DESCRIPTOR the completer's descriptor for a `#value` class, for an
//! `#abstract` one with constrained fields a read-only Array of the fields' constraints parallel
//! to the instance layout, else `nil` (see "Escape schemas" for an exception class);
//! SUBCLASSES an Array (possibly empty) of the direct subclasses' class objects in plan
//! order; PACKAGE the package Symbol; DOMAIN the `#domain` Symbol or `nil`;
//! EXPORT_PROJECTION the class's own `ExportProjection` (see "Export projections") or `nil`.
//!
//! A metaclass object has `Metaclass`'s instance slots (sixteen): SUPERCLASS is the
//! superclass's metaclass object, or for the root class the class object of `Class` (or
//! `nil`); FORMAT is `encode(Pointers, class_side.len())`; NAME `nil`;
//! INSTANCE_VARIABLE_NAMES the Symbols of the class-instance variables this class declares;
//! CLASS_VARIABLES (`class_object::CLASS_SIDE_DECLARATIONS`) the class side's declarations
//! record: an Array (possibly empty) of read-only `{ name. form }` pairs, one per class
//! variable or class-instance variable the class declares with a form
//! ([`crate::PlannedClass::declarations`]: `var`, `local`, `dynamic` or `once`; every constant
//! as `var` under `#classVariables : #classic`), its name Symbol first and the form Symbol
//! second (runtime layout version 8, ADR-021 F.1; a form's initialisation rule lives in the
//! facility the binding holds, not here), runtime-protected until `Smalltalk bootstrapSeal`
//! seals the class side (ADR-014; class variables themselves are reached through binding
//! literals, never by lookup); CATEGORY and COMMENT `nil`; THIS_CLASS the class object;
//! CLASS_INDEX the metaclass index; KIND `KIND_IDENTITY`; DESCRIPTOR `nil`; SUBCLASSES the direct
//! subclasses' metaclass objects; PACKAGE the package Symbol; DOMAIN `nil`; EXPORT_PROJECTION
//! `nil`.
//!
//! # Method dictionaries (`mt_core::layout::method_dictionary`)
//!
//! One per class and per metaclass, even when empty. SELECTORS and METHODS are parallel
//! Arrays of `mt_heap::method_dictionary::capacity_for(SIZE)` slots, a power of two; an entry lies
//! at the first free slot from its selector's home slot on, the low bits of the Symbol's hash
//! (ADR-039 B, option 2; image format 2), every other slot is `nil`. The entries are added in plan
//! order (package, file, source order), so two builds of one plan are byte-identical. Lookup is a
//! probe from the home slot comparing Symbol identity.
//!
//! # Compiled code (`mt_bytecode::layout`)
//!
//! Slots 0–9 are the header, slots 10.. the literals in literal-index order.
//!
//! - **PRIMITIVE**: `nil`, or a 4-slot Array `[name Symbol, module Symbol or nil, effect
//!   Symbol (`EffectCategory::symbol`), error-variable temp index SmallInteger or nil]`.
//! - **BYTECODES**: a completed `ByteArray` value holding the bytecodes.
//! - **TEMPS**: an Array (possibly empty) with one 2-slot Array `[name Symbol, kind Symbol]`
//!   per temporary slot, kind `#argument`, `#temporary` or `#binding` (`TempKind::label`).
//! - **PRAGMAS** (methods): `nil` when the method has none, else an Array with one 2-slot
//!   Array `[selector Symbol, Array of the lowered literal arguments]` per pragma in source
//!   order; `primitive:` is not among them (it is PRIMITIVE).
//! - **SOURCE**: for a method a completed String value with the `pattern body` source, or
//!   `nil` when sources are omitted (`BootOptions::include_sources`); for a block a 2-slot
//!   Array `[start, end]` of SmallIntegers, the block's byte range in its method's source, or
//!   `nil` when sources are omitted.
//! - **CATEGORY** (methods, ADR-005 bytecode version 2): the method's `{ #category : ... }`
//!   Symbol from the Tonel source (the protocol browsers group selectors by), or `nil` when the
//!   source declared none (doits). Blocks hold `nil` in the matching **RESERVED** slot so both
//!   literal frames start at slot 11.
//! - **HOME_METHOD** (blocks): the `CompiledMethod` object; **HOME_DEPTH** a SmallInteger;
//!   **CONTAINS_NLR** `true`/`false`.
//! - **MANIFEST** (blocks): a `CaptureManifest` instance whose slots follow the corpus
//!   class's instance variables by name: `immutableBindings` and `mutableCells` are Arrays
//!   of 3-slot Arrays `[name Symbol, scope level SmallInteger, index SmallInteger]` for the
//!   entries of that kind (the `self` entry is not listed); `referencesSelf` a Boolean;
//!   `homeDescriptor` a 4-slot Array `[class name Symbol, selector Symbol, depth
//!   SmallInteger, hasNonLocalReturn Boolean]`; `nestedDependencies` an Array of the
//!   MANIFEST objects of the block's directly nested block literals in literal order;
//!   `hasNonLocalReturn` a Boolean.
//!
//! Literals: SmallIntegers and Characters are immediates; an integer outside ±2⁶² is a
//! `LargeInteger` byte value (two's complement, little-endian, minimal); a Float a one-word
//! value; Strings, Symbols and ByteArrays byte values (Symbols interned); `nil`/`true`/`false`
//! the well-known objects; an array literal a completed `LiteralArray` (§1.11, ADR-042), its
//! elements made first, so that a nested one is complete before the one around it; a block its
//! `CompiledBlock` object; `Global` and `ClassVariable` literals the
//! binding objects.
//! Scaled decimals are rejected (no corpus class yet).
//!
//! A capture-plan literal (`Literal::CapturePlan`, ADR-022 J row 3; slice WS-B8.1) becomes the
//! completed `CapturePlan` value `CapturePlan snapshotting: names` answers, its slots by the
//! corpus class's fields ([`CAPTURE_PLAN_SLOTS`]): `snapshotting` a `LiteralArray` of the
//! name Symbols in the literal's order (distinct, first occurrence kept by the compiler);
//! `borrowing` and `allocating` one empty `LiteralArray`, which an empty `snapshotting` is
//! as well, as the empty facets of a plan the corpus builds hold `CapturePlan noEntries`' one, so
//! that the two plans are `=` and `==` —; `snapshotKey` the String value of the
//! distinct names in ascending byte order separated by spaces (`CapturePlan class >> keyOf:`,
//! `''` for none); `requestKey` `nil` (no requests). The value completes through the completer
//! like every boot value (`complete_pointer_value`: its descriptor's equality key, so its hash
//! is the one a plan built at run time gets). A corpus without the class refuses the literal
//! ([`LowerError::MissingClass`]).
//!
//! # Escape schemas
//!
//! An exception class's `#escapeSchema` header becomes an `ExceptionEscapeSchema` instance in
//! the class object's `DESCRIPTOR` slot (the slot holds the value descriptor of a value class
//! or the escape-schema descriptor of an exception class). Its slots follow the corpus class's
//! instance variables by name ([`ESCAPE_SCHEMA_SLOTS`]): `exceptionClass` = the class object;
//! `tagName` = the `#tag` Symbol; `version` = SmallInteger 1 ([`ESCAPE_SCHEMA_VERSION`]);
//! `delivery` = `#typed` / `#descriptive` Symbol or `nil`; `fields` = Array of 2-slot Arrays
//! `[field Symbol, representation-kind Symbol]` in header order; `omissions` = Array of
//! 2-slot Arrays `[field Symbol, reconstruction default]` where the default is the lowered
//! STON literal (`nil`, `true`, `false`, SmallInteger, String value, Symbol, Array of
//! lowered items, or an Array of 2-slot `[key, value]` Arrays for a dictionary);
//! `causalLimit` = SmallInteger or `nil`; `resumption` = a kind of
//! `mt_core::layout::exception_escape_schema::ANSWER_KINDS` as a Symbol, or `nil`; `summary` =
//! Array of 2-slot Arrays `[field Symbol, alternative Symbol]` in header order (`#resumption` and
//! `#summary`, §19.12.2, §19.12.3; ADR-041 H.2). The instance and every Array are read-only (tag 1,
//! `freeze`). Only the class's own header is lowered — a subclass without `#escapeSchema` has
//! `DESCRIPTOR` `nil` (§19.11.2: schemas are not inherited). The plan validates the header
//! before lowering (`BootPlan`, `BootErrorKind::Schema`; §19.11.1, ADR-011 F.2): every field
//! and omission names a stored instance variable, the runtime-handled `signalContext`, `cause`
//! and `lapsedOffer` are never payload and need no omission, every other stored variable is a
//! field or an explicit omission, every kind is one of
//! `mt_core::layout::exception_escape_schema::REPRESENTATION_KINDS` (§19.11.4), and `#summary`
//! gives declared fields one of its `SUMMARY_ALTERNATIVES`.
//!
//! # Export projections (ADR-016 §3)
//!
//! A class's `#exportProjection` header — validated completely by the plan
//! (`crate::projection::validate_projection`, `BootErrorKind::Projection`) — becomes an
//! `ExportProjection` instance in the class object's `EXPORT_PROJECTION` slot; so does the
//! built-in projection of every kernel collection and stream the plan contains
//! (`crate::projection::KERNEL_PROJECTIONS`). The corpus class's instance layout must be exactly
//! `crate::projection::EXPORT_PROJECTION_SLOTS`, the order of
//! `mt_core::layout::export_projection`, because the encoder reads by position (the lowering
//! refuses another layout with `LowerError::MissingSlot`). PROJECTED_CLASS = the class object;
//! VERSION = SmallInteger 1; FIELDS = Array of 2-slot Arrays `[field Symbol, kind Symbol]` in
//! header order (empty for a kernel projection); KERNEL = the extraction Symbol of a kernel
//! projection or `nil`; DEPTH_LIMIT, NODE_LIMIT, BYTE_LIMIT, SEQUENCE_LIMIT = the declared
//! `#depth`, `#nodes`, `#bytes`, `#sequenceLength` or `nil`. The instance and every Array are
//! read-only (tag 1, `freeze`); its identity is the projection's nominal tag. Only the class's
//! own declaration is lowered: a subclass without one holds `nil`, and the encoder finds the
//! superclass's along the chain (marking the description `#inherited`).
//!
//! # Globals (`mt_core::layout::globals_table`, `global_binding`)
//!
//! One binding `[KEY Symbol, VALUE, OREC]` per name of [`BootPlan::globals`], its OREC
//! `Unlocked(0)` (layout version 7); the value is the class object for a class name, a fresh
//! instance for a package `#globals` entry (identity classes only, named slots `nil`), otherwise
//! `nil`. KEYS and BINDINGS are parallel Arrays sorted by name (byte order) with capacity
//! `(SIZE + 1).next_power_of_two()`.
//!
//! # The declared bindings and the package records (ADR-021 F.1, C.1; slice WS-B7.1)
//!
//! The class-side forms need no lowering of their own beyond the record's pairs: the planner
//! compiles the generated class-side `initializeDeclaredBindings` of every class that declares a
//! `local`, `dynamic` or `once` binding ([`crate::plan::declared_bindings_source`]) as an
//! ordinary method of the plan — category `class initialization`, its source kept like any
//! method's —, and `Smalltalk bootstrapClasses` runs it before the class-side `initialize`, in
//! the boot process, so the facilities (`ProcessLocal`, `DynamicBinding`, `WriteOnce`) are
//! region-0 objects and the bindings holding them are sealed with every other constant.
//!
//! The package manifests become `Package` values when the corpus has the class `Package`
//! (`System`, `#kind : #value` with the fields `name`, `requires`, `temporaries`,
//! `classVariables` and `comment`; [`PACKAGE_SLOTS`]): one completed value per manifest in load
//! order — the name Symbol, a read-only Array of the required names as Symbols, the two policy
//! Symbols (`#immutable` or `#classic`) and the comment String or `nil` —, gathered into a
//! read-only Array bound as the VALUE of the class variable `Packages` of `SystemDictionary`
//! (`Smalltalk packages` answers it; `bootstrapSeal` seals the binding). A corpus with
//! `Package` but no such class variable is a [`LowerError::UnknownClassVariable`]; one without
//! the class (the small corpora of the tests) carries no records.
//!
//! # Special objects (`mt_core::layout::special_objects`)
//!
//! NIL/TRUE/FALSE; SMALLTALK the instance bound to the global `Smalltalk` (or `nil`);
//! CLASS_TABLE an Array of the class objects by class index (class objects at `0..n`,
//! metaclass objects at `n..2n`); SYMBOL_TABLE a 3-slot object with SYMBOLS (every interned
//! Symbol, hashed by its semantic hash, 2^k ≥ 4 × SIZE slots; ADR-038 B), SIZE and
//! TOMBSTONES 0; ENTRY_POINT `nil`; GLOBALS the globals table; SPECIAL_SELECTORS the 14 Symbols in
//! `SpecialSelector` index order; WELL_KNOWN_CLASSES the class objects by
//! `well_known_classes::NAMES`, `nil` where the corpus lacks the class.
//!
//! # Required corpus classes
//!
//! `UndefinedObject`, `True`, `False`, `Symbol`, `Array`, `ByteArray` and `Metaclass`
//! always; `String` for comments and sources; `CompiledMethod`/`CompiledBlock`/
//! `CaptureManifest` for methods and blocks; `LargeInteger`/`Float` for such literals;
//! `ValueDescriptor`, `String`, `SmallInteger`, `LargeInteger`, `Float`, `Fraction` and
//! `Character` are passed to the completer, which (`mt-values`) requires all of them.

use std::collections::BTreeMap;
use std::fmt;

use mt_bytecode::layout::{block, method};
use mt_bytecode::{
    CaptureEntry, CaptureKind, CaptureManifest, CompiledBlock, CompiledMethod, Literal, PragmaDecl,
    PrimitiveDecl, SpecialSelector, TempDecl,
};
use mt_core::layout::{
    IMAGE_SHARED_TAG, class_object, global_binding, globals_table, method_dictionary,
    special_objects, structured_failure, symbol_table, well_known_classes,
};
use mt_core::{Branch, ClassIndex, Format, Oop, Tag};
use mt_syntax::tonel::{ClassKind, EscapeSchema, ExportProjectionDecl, InstanceShape, StonValue};

use crate::bigint::BigInt;
use crate::image::{
    ClassHandles, ClassSpec, CoreClasses, ImageBuilder, WellKnownObjects, heap_format,
};
use crate::plan::{BootOptions, BootPlan, PlannedClass, PlannedDeclaration};
use crate::values::ValueClassDecl;

/// The ownership tag of the identity objects the boot creates for application code: the
/// boot-created shared region (`mt_core::layout::IMAGE_SHARED_TAG`).
pub const SHARED: Tag = Tag(IMAGE_SHARED_TAG);

/// The instance variables of the corpus class `ScaledDecimal`, exactly and in this order: the
/// exact value in lowest terms and the scale, which `mt-values` reads by position (§1.8.4 as the
/// administrator's decision D175 revised it).
pub const SCALED_DECIMAL_SLOTS: [&str; 3] = ["numerator", "denominator", "scale"];

/// The instance variables of the corpus class `StructuredFailure`, the inherited ones first, in the
/// order of `mt_core::layout::structured_failure`: the runtime writes each by position when it
/// delivers a failure (§27.6.4), so a kernel without one of them would fail only then.
pub const STRUCTURED_FAILURE_SLOTS: [&str; structured_failure::SLOT_COUNT] = [
    "messageText",
    "signalContext",
    "cause",
    "lapsedOffer",
    "kind",
    "failures",
    "positions",
    "operationFailures",
    "omitted",
    "truncated",
    "cancellation",
    "bodyFailure",
];

/// The exact value and the scale of a scaled-decimal literal (the administrator's decisions D175
/// and D176): the decimal mantissa's value as `numerator / denominator` in lowest terms
/// (denominator 1 for an integral value) and the greater of the digits after `s` (`scale`, the
/// parser's) and the mantissa's fraction digits, ManyTalk's choice so that every literal's
/// printString reads back: `1.5s2` is `3/2` at scale 2, `3s` `3` at scale 0, `1.234s2` `617/500`
/// at scale 3, `1.5s0` `3/2` at scale 1 and `3.14159s2` at scale 5. `None` for a literal with a radix, which a scaled decimal
/// does not take, and for one whose scale exceeds `mt_values::Number::MAX_SCALE` (1000), checked
/// before any power of ten is computed. No literal has both a scale and an exponent: the lexer
/// reads a scale only after a mantissa without one, so `1.5e2s2` is the Float `1.5e2` sent the
/// unary message `s2`, as ANSI's grammar and Pharo read it.
pub fn scaled_decimal_value(
    text: &str,
    scale: u32,
) -> Option<(mt_values::Integer, mt_values::Integer, u64)> {
    use mt_values::{Integer, Number};
    let parts = mt_syntax::lexer::NumberParts::parse(text)?;
    let fraction = parts.fraction_digits.unwrap_or("");
    let scale = u64::from(scale).max(fraction.len() as u64);
    if parts.radix != 10 || scale > Number::MAX_SCALE {
        return None;
    }
    let digits = parts.integer_digits.bytes().chain(fraction.bytes());
    let digits = BigInt::from_digits(digits, 10)?;
    let mut num = Integer::from_le_twos_complement(&digits.to_twos_complement_le());
    if parts.negative {
        num = -&num;
    }
    let ten = Integer::from_i64(10);
    let mut den = Integer::one();
    for _ in 0..fraction.len() {
        den = &den * &ten;
    }
    match Number::scaled_decimal(num, den, scale).ok()? {
        Number::ScaledDecimal(value, scale) => Some((
            value.numerator().clone(),
            value.denominator().clone(),
            scale,
        )),
        _ => None,
    }
}

/// The instance variables of the corpus class `CaptureManifest` whose slots a MANIFEST fills.
pub const CAPTURE_MANIFEST_SLOTS: [&str; 6] = [
    "immutableBindings",
    "mutableCells",
    "referencesSelf",
    "homeDescriptor",
    "nestedDependencies",
    "hasNonLocalReturn",
];

/// The fields of the corpus value class `CapturePlan` (`Kernel-Closures`; ADR-013) a
/// capture-plan literal fills, by name (ADR-022 J row 3): the class's whole layout, so a plan
/// literal sets every slot.
pub const CAPTURE_PLAN_SLOTS: [&str; 7] = [
    "snapshotting",
    "borrowing",
    "allocating",
    "snapshotKey",
    "requestKey",
    "answering",
    "supervised",
];

/// The instance variables of the corpus class `ExceptionEscapeSchema` whose slots a lowered
/// `#escapeSchema` fills.
pub const ESCAPE_SCHEMA_SLOTS: [&str; 9] = [
    "exceptionClass",
    "tagName",
    "version",
    "delivery",
    "fields",
    "omissions",
    "causalLimit",
    "resumption",
    "summary",
];

/// The schema version written into every lowered escape schema (§19.11.2).
pub const ESCAPE_SCHEMA_VERSION: i64 = 1;

/// The fields of the corpus value class `Package` (`System`; ADR-021 C.1) a lowered manifest
/// fills, by name: the lowering finds each in the class's layout.
pub const PACKAGE_SLOTS: [&str; 5] = [
    "name",
    "requires",
    "temporaries",
    "classVariables",
    "comment",
];

/// The class variable of `SystemDictionary` that holds the read-only Array of `Package` values
/// (`Smalltalk packages`, ADR-021 C.1).
pub const PACKAGES_CLASS_VARIABLE: &str = "Packages";

/// Slot indices of an `ExceptionEscapeSchema` instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EscapeSchemaSlots {
    /// Number of named slots of the class.
    pub len: usize,
    /// `exceptionClass`.
    pub exception_class: usize,
    /// `tagName`.
    pub tag_name: usize,
    /// `version`.
    pub version: usize,
    /// `delivery`.
    pub delivery: usize,
    /// `fields`.
    pub fields: usize,
    /// `omissions`.
    pub omissions: usize,
    /// `causalLimit`.
    pub causal_limit: usize,
    /// `resumption`.
    pub resumption: usize,
    /// `summary`.
    pub summary: usize,
}

impl EscapeSchemaSlots {
    /// The slots of an `ExceptionEscapeSchema` class whose whole instance layout is `layout`;
    /// `Err(name)` names the first instance variable the layout lacks.
    pub fn from_layout(layout: &[String]) -> Result<EscapeSchemaSlots, &'static str> {
        let index = |slot: &'static str| layout.iter().position(|name| name == slot).ok_or(slot);
        Ok(EscapeSchemaSlots {
            len: layout.len(),
            exception_class: index(ESCAPE_SCHEMA_SLOTS[0])?,
            tag_name: index(ESCAPE_SCHEMA_SLOTS[1])?,
            version: index(ESCAPE_SCHEMA_SLOTS[2])?,
            delivery: index(ESCAPE_SCHEMA_SLOTS[3])?,
            fields: index(ESCAPE_SCHEMA_SLOTS[4])?,
            omissions: index(ESCAPE_SCHEMA_SLOTS[5])?,
            causal_limit: index(ESCAPE_SCHEMA_SLOTS[6])?,
            resumption: index(ESCAPE_SCHEMA_SLOTS[7])?,
            summary: index(ESCAPE_SCHEMA_SLOTS[8])?,
        })
    }
}

/// Capacity of a table array for `size` entries: a power of two with at least one trailing
/// `nil`.
pub fn table_capacity(size: usize) -> usize {
    (size + 1).next_power_of_two()
}

/// An empty, runtime-protected method dictionary with room for `count` entries
/// (`mt_core::layout::method_dictionary`; ADR-039 B, option 2), its three objects of the class
/// `array`: the lowering's, one a class and one a metaclass, and the live compiler's for a class
/// under definition. Its entries come through [`ImageBuilder::add_method`].
pub(crate) fn method_dictionary_for<B: ImageBuilder>(
    b: &mut B,
    array: ClassIndex,
    count: usize,
) -> Result<B::Handle, B::Error> {
    let slots = |b: &mut B, len: usize| b.allocate(array, Format::Pointers, len, Tag::RUNTIME);
    let dictionary = slots(b, method_dictionary::SLOT_COUNT)?;
    let capacity = mt_heap::method_dictionary::capacity_for(count);
    let selectors = slots(b, capacity)?;
    let methods = slots(b, capacity)?;
    let size = b.small_integer(0)?;
    b.set_slot(dictionary, method_dictionary::SELECTORS, selectors)?;
    b.set_slot(dictionary, method_dictionary::METHODS, methods)?;
    b.set_slot(dictionary, method_dictionary::SIZE, size)?;
    Ok(dictionary)
}

/// Why a plan could not be lowered. `E` is the builder's error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LowerError<E> {
    /// The plan has errors; nothing was lowered.
    PlanErrors(usize),
    /// The heap refused an operation.
    Builder(E),
    /// A class the lowering needs is not in the plan.
    MissingClass {
        /// The class name.
        name: String,
        /// What it was needed for.
        needed_for: String,
    },
    /// A scaled-decimal literal the lowering cannot represent: one with a radix, or with a scale
    /// above `mt_values::Number::MAX_SCALE` (1000; D175).
    UnsupportedLiteral {
        /// `Class>>selector`.
        method: String,
        /// The literal text.
        literal: String,
    },
    /// A corpus class lacks an instance variable that the lowering or the runtime fills by position:
    /// `CaptureManifest`, `ExportProjection`, [`STRUCTURED_FAILURE_SLOTS`] and others.
    MissingSlot {
        /// The class.
        class: String,
        /// The instance variable.
        slot: String,
    },
    /// The corpus class `CapturePlan` has an instance variable a capture-plan literal cannot fill
    /// (ADR-022 J row 3: the lowering fills [`CAPTURE_PLAN_SLOTS`]).
    UnexpectedSlot {
        /// The class.
        class: String,
        /// The instance variable.
        slot: String,
    },
    /// A method refers to a global the plan does not list.
    UnknownGlobal {
        /// `Class>>selector`, or `#globals` for a package manifest.
        method: String,
        /// The global name.
        name: String,
    },
    /// A method refers to a class variable no class declares.
    UnknownClassVariable {
        /// `Class>>selector`.
        method: String,
        /// The declaring class.
        class: String,
        /// The variable.
        name: String,
    },
    /// A package `#globals` entry names a value class; only identity classes are
    /// instantiated at boot.
    ValueGlobal {
        /// The global.
        global: String,
        /// The class.
        class: String,
    },
    /// An integer literal the lowering cannot read.
    IntegerLiteral {
        /// `Class>>selector`.
        method: String,
        /// The literal text.
        text: String,
    },
    /// The corpus's `ScaledDecimal` has other instance variables than
    /// [`SCALED_DECIMAL_SLOTS`], which `mt-values` reads by position (D175).
    ScaledDecimalLayout {
        /// Its instance variables, space-separated.
        found: String,
    },
}

impl<E> From<E> for LowerError<E> {
    fn from(error: E) -> Self {
        LowerError::Builder(error)
    }
}

impl<E: fmt::Display> fmt::Display for LowerError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LowerError::PlanErrors(n) => write!(f, "the plan has {n} errors"),
            LowerError::Builder(e) => write!(f, "{e}"),
            LowerError::MissingClass { name, needed_for } => {
                write!(
                    f,
                    "the corpus defines no class {name}, needed for {needed_for}"
                )
            }
            LowerError::UnsupportedLiteral { method, literal } => write!(
                f,
                "{method}: the scaled decimal {literal} is not decimal digits with a scale of at \
                 most 1000"
            ),
            LowerError::MissingSlot { class, slot } => {
                write!(f, "{class} has no instance variable {slot}")
            }
            LowerError::UnexpectedSlot { class, slot } => write!(
                f,
                "{class} has the instance variable {slot}, which a capture-plan literal cannot fill"
            ),
            LowerError::UnknownGlobal { method, name } => {
                write!(f, "{method}: the global {name} is not in the plan")
            }
            LowerError::UnknownClassVariable {
                method,
                class,
                name,
            } => write!(f, "{method}: {class} declares no class variable {name}"),
            LowerError::ValueGlobal { global, class } => write!(
                f,
                "the global {global} names the value class {class}; only identity classes are instantiated at boot"
            ),
            LowerError::IntegerLiteral { method, text } => {
                write!(f, "{method}: cannot read the integer literal {text}")
            }
            LowerError::ScaledDecimalLayout { found } => write!(
                f,
                "ScaledDecimal has the instance variables {found}; the runtime reads exactly {}",
                SCALED_DECIMAL_SLOTS.join(" ")
            ),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for LowerError<E> {}

/// Counts of a lowering.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LowerStats {
    /// Classes (each with a metaclass).
    pub classes: usize,
    /// Value classes declared through the completer (`#kind : #value`).
    pub value_classes: usize,
    /// Exception classes with a lowered `#escapeSchema`.
    pub escape_schemas: usize,
    /// Classes with an established export projection (ADR-016 §3): declared ones and the
    /// built-in kernel ones.
    pub export_projections: usize,
    /// Methods installed.
    pub methods: usize,
    /// Compiled blocks.
    pub blocks: usize,
    /// Interned symbols.
    pub symbols: usize,
    /// Global bindings.
    pub globals: usize,
    /// Literal arrays (nested ones included).
    pub literal_arrays: usize,
    /// Capture-plan literals (ADR-022 J row 3): the `CapturePlan` values of literal `under:`
    /// plans, each with its snapshot Array, one empty facet Array and its key String (counted
    /// among `strings`).
    pub capture_plans: usize,
    /// `LargeInteger` literals.
    pub large_integers: usize,
    /// Float literals.
    pub floats: usize,
    /// ScaledDecimal literals (D175).
    pub scaled_decimals: usize,
    /// String literals, comments and sources.
    pub strings: usize,
}

impl LowerStats {
    /// Adds the per-code counts (blocks, literal arrays, capture plans, large integers, floats,
    /// scaled decimals, strings) of a [`CodeLowerer`].
    pub fn add_code(&mut self, code: &LowerStats) {
        self.blocks += code.blocks;
        self.literal_arrays += code.literal_arrays;
        self.capture_plans += code.capture_plans;
        self.large_integers += code.large_integers;
        self.floats += code.floats;
        self.scaled_decimals += code.scaled_decimals;
        self.strings += code.strings;
    }
}

impl fmt::Display for LowerStats {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} classes ({} value classes declared, {} escape schemas, {} export projections), {} methods, {} blocks, {} symbols, {} globals, {} literal arrays, {} capture plans, {} large integers, {} floats, {} scaled decimals, {} strings",
            self.classes,
            self.value_classes,
            self.escape_schemas,
            self.export_projections,
            self.methods,
            self.blocks,
            self.symbols,
            self.globals,
            self.literal_arrays,
            self.capture_plans,
            self.large_integers,
            self.floats,
            self.scaled_decimals,
            self.strings
        )
    }
}

type Res<T, B> = Result<T, LowerError<<B as ImageBuilder>::Error>>;

/// Lowers a plan without errors into `builder` and installs the image root; the caller then
/// writes the image ([`ImageBuilder::write_image`]).
pub fn lower_plan<B: ImageBuilder>(
    plan: &BootPlan,
    options: &BootOptions,
    builder: &mut B,
) -> Res<LowerStats, B> {
    if !plan.is_ok() {
        return Err(LowerError::PlanErrors(plan.errors.len()));
    }
    let positions: BTreeMap<&str, usize> = plan
        .classes
        .iter()
        .enumerate()
        .map(|(k, c)| (c.name.as_str(), k))
        .collect();
    let indices = define_records(plan, builder, &positions)?;
    let core = Core::resolve(plan, &positions, &indices)?;
    builder.set_immediate_classes(
        core.immediate(plan, &positions, &indices, "SmallInteger"),
        core.immediate(plan, &positions, &indices, "Character"),
        core.immediate(plan, &positions, &indices, "SmallFloat"),
    )?;
    let known = builder.install_well_known_objects(&CoreClasses {
        undefined_object: core.undefined_object,
        true_class: core.true_class,
        false_class: core.false_class,
        symbol: core.symbol,
        byte_array: core.byte_array,
        array: core.array,
        value_descriptor: core.value_descriptor,
        string: core.string,
        small_integer: core.small_integer,
        large_integer: core.large_integer,
        float: core.float,
        fraction: core.fraction,
        character: core.character,
        scaled_decimal: core.scaled_decimal,
        literal_array: core.literal_array,
    })?;
    Lowering {
        plan,
        options,
        b: builder,
        indices,
        core,
        known,
        classes: BTreeMap::new(),
        subclasses: BTreeMap::new(),
        global_bindings: BTreeMap::new(),
        class_variable_bindings: BTreeMap::new(),
        dictionaries: BTreeMap::new(),
        smalltalk: None,
        stats: LowerStats::default(),
    }
    .run()
}

fn branch_of(kind: ClassKind) -> Branch {
    match kind {
        ClassKind::Identity => Branch::Identity,
        ClassKind::Value | ClassKind::Abstract => Branch::Value,
    }
}

fn kind_code(kind: ClassKind) -> i64 {
    match kind {
        ClassKind::Identity => class_object::KIND_IDENTITY,
        ClassKind::Value => class_object::KIND_VALUE,
        ClassKind::Abstract => class_object::KIND_ABSTRACT,
    }
}

/// The heap format of `class`'s instances: every Tonel shape has one since slice WS-W2.2 gave
/// `#ephemeron` the format kind 5 (ADR-023 D.1).
fn format_of(class: &PlannedClass) -> Format {
    heap_format(class.shape)
}

/// Defines the class records, then the metaclass records; answers `(class, metaclass)`
/// indices per plan position.
fn define_records<B: ImageBuilder>(
    plan: &BootPlan,
    b: &mut B,
    positions: &BTreeMap<&str, usize>,
) -> Res<Vec<(ClassIndex, ClassIndex)>, B> {
    let mut class_indices = Vec::with_capacity(plan.classes.len());
    for class in &plan.classes {
        let superclass = class
            .superclass
            .as_deref()
            .map(|s| class_indices[positions[s]]);
        let index = b.define_class(ClassSpec {
            format: format_of(class),
            branch: branch_of(class.kind),
            instance_size: class.layout.instance.len() as u32,
            superclass,
        })?;
        class_indices.push(index);
    }
    let class_class = positions.get("Class").map(|&p| class_indices[p]);
    let mut meta_indices = Vec::with_capacity(plan.classes.len());
    for class in &plan.classes {
        let superclass = match class.superclass.as_deref() {
            Some(s) => Some(meta_indices[positions[s]]),
            None => class_class,
        };
        let index = b.define_class(ClassSpec {
            format: Format::Pointers,
            branch: Branch::Identity,
            instance_size: class.layout.class_side.len() as u32,
            superclass,
        })?;
        meta_indices.push(index);
    }
    Ok(class_indices.into_iter().zip(meta_indices).collect())
}

/// The class indices the lowering needs by name.
struct Core {
    undefined_object: ClassIndex,
    true_class: ClassIndex,
    false_class: ClassIndex,
    symbol: ClassIndex,
    byte_array: ClassIndex,
    array: ClassIndex,
    metaclass: ClassIndex,
    metaclass_slots: usize,
    string: Option<ClassIndex>,
    small_integer: Option<ClassIndex>,
    large_integer: Option<ClassIndex>,
    float: Option<ClassIndex>,
    fraction: Option<ClassIndex>,
    character: Option<ClassIndex>,
    /// `ScaledDecimal` (D175), whose instance layout must be exactly
    /// [`SCALED_DECIMAL_SLOTS`] (`mt-values` reads it by position).
    scaled_decimal: Option<ClassIndex>,
    literal_array: Option<ClassIndex>,
    compiled_method: Option<ClassIndex>,
    compiled_block: Option<ClassIndex>,
    capture_manifest: Option<ClassIndex>,
    value_descriptor: Option<ClassIndex>,
    manifest_slots: Option<ManifestSlots>,
    capture_plan: Option<(ClassIndex, CapturePlanSlots)>,
    escape_schema: Option<ClassIndex>,
    escape_schema_slots: Option<EscapeSchemaSlots>,
    /// `ExportProjection`, whose instance layout must be exactly
    /// [`crate::projection::EXPORT_PROJECTION_SLOTS`] (the encoder reads it by position).
    export_projection: Option<ClassIndex>,
}

impl Core {
    fn resolve<E>(
        plan: &BootPlan,
        positions: &BTreeMap<&str, usize>,
        indices: &[(ClassIndex, ClassIndex)],
    ) -> Result<Core, LowerError<E>> {
        let optional = |name: &str| positions.get(name).map(|&p| indices[p].0);
        let required = |name: &str, needed_for: &str| {
            optional(name).ok_or_else(|| LowerError::MissingClass {
                name: name.to_string(),
                needed_for: needed_for.to_string(),
            })
        };
        let manifest_slots = match plan.class("CaptureManifest") {
            Some(class) => Some(ManifestSlots::from_layout(&class.layout.instance).map_err(
                |slot| LowerError::MissingSlot {
                    class: class.name.clone(),
                    slot: slot.to_string(),
                },
            )?),
            None => None,
        };
        let capture_plan = match plan.class("CapturePlan") {
            Some(class) => Some((
                required("CapturePlan", "capture-plan literals")?,
                CapturePlanSlots::from_layout(&class.layout.instance).map_err(|problem| {
                    match problem {
                        PlanLayoutError::Missing(slot) => LowerError::MissingSlot {
                            class: class.name.clone(),
                            slot,
                        },
                        PlanLayoutError::Unexpected(slot) => LowerError::UnexpectedSlot {
                            class: class.name.clone(),
                            slot,
                        },
                    }
                })?,
            )),
            None => None,
        };
        let escape_schema_slots = match plan.class("ExceptionEscapeSchema") {
            Some(class) => Some(
                EscapeSchemaSlots::from_layout(&class.layout.instance).map_err(|slot| {
                    LowerError::MissingSlot {
                        class: class.name.clone(),
                        slot: slot.to_string(),
                    }
                })?,
            ),
            None => None,
        };
        if let Some(class) = plan.class("ScaledDecimal")
            && class.layout.instance != SCALED_DECIMAL_SLOTS
        {
            return Err(LowerError::ScaledDecimalLayout {
                found: class.layout.instance.join(" "),
            });
        }
        for (name, expected) in [
            (
                "ExportProjection",
                &crate::projection::EXPORT_PROJECTION_SLOTS[..],
            ),
            ("StructuredFailure", &STRUCTURED_FAILURE_SLOTS),
        ] {
            let Some(class) = plan.class(name) else {
                continue;
            };
            if let Some(k) = (0..expected.len())
                .find(|&k| class.layout.instance.get(k).map(String::as_str) != Some(expected[k]))
            {
                return Err(LowerError::MissingSlot {
                    class: class.name.clone(),
                    slot: format!("{} at position {k}", expected[k]),
                });
            }
        }
        Ok(Core {
            undefined_object: required("UndefinedObject", "nil")?,
            true_class: required("True", "true")?,
            false_class: required("False", "false")?,
            symbol: required("Symbol", "the symbol table")?,
            byte_array: required("ByteArray", "bytecodes and the value-domain state")?,
            array: required("Array", "the special-objects array and the runtime tables")?,
            metaclass: required("Metaclass", "the metaclass objects")?,
            metaclass_slots: plan
                .class("Metaclass")
                .map_or(class_object::SLOT_COUNT, |c| c.layout.instance.len()),
            string: optional("String"),
            small_integer: optional("SmallInteger"),
            large_integer: optional("LargeInteger"),
            float: optional("Float"),
            fraction: optional("Fraction"),
            character: optional("Character"),
            scaled_decimal: optional("ScaledDecimal"),
            literal_array: optional("LiteralArray"),
            compiled_method: optional("CompiledMethod"),
            compiled_block: optional("CompiledBlock"),
            capture_manifest: optional("CaptureManifest"),
            value_descriptor: optional("ValueDescriptor"),
            manifest_slots,
            capture_plan,
            escape_schema: optional("ExceptionEscapeSchema"),
            escape_schema_slots,
            export_projection: optional("ExportProjection"),
        })
    }

    /// The classes the code lowering needs.
    fn code_classes(&self) -> CodeClasses {
        CodeClasses {
            array: self.array,
            literal_array: self.literal_array,
            byte_array: self.byte_array,
            string: self.string,
            large_integer: self.large_integer,
            float: self.float,
            scaled_decimal: self.scaled_decimal,
            compiled_method: self.compiled_method,
            compiled_block: self.compiled_block,
            capture_manifest: self.capture_manifest,
            manifest_slots: self.manifest_slots,
            capture_plan: self.capture_plan,
        }
    }

    /// The class index of an immediate class, when the corpus declares it as such.
    fn immediate(
        &self,
        plan: &BootPlan,
        positions: &BTreeMap<&str, usize>,
        indices: &[(ClassIndex, ClassIndex)],
        name: &str,
    ) -> Option<ClassIndex> {
        let &position = positions.get(name)?;
        (plan.classes[position].shape == InstanceShape::Immediate).then(|| indices[position].0)
    }
}

/// Slot indices of a `CaptureManifest` instance, by the corpus class's instance variables
/// ([`CAPTURE_MANIFEST_SLOTS`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ManifestSlots {
    /// Number of named slots of the class.
    pub len: usize,
    /// `immutableBindings`.
    pub immutable_bindings: usize,
    /// `mutableCells`.
    pub mutable_cells: usize,
    /// `referencesSelf`.
    pub references_self: usize,
    /// `homeDescriptor`.
    pub home_descriptor: usize,
    /// `nestedDependencies`.
    pub nested_dependencies: usize,
    /// `hasNonLocalReturn`.
    pub has_non_local_return: usize,
}

impl ManifestSlots {
    /// The slots of a `CaptureManifest` class whose whole instance layout is `layout`;
    /// `Err(name)` names the first instance variable the layout lacks.
    pub fn from_layout(layout: &[String]) -> Result<ManifestSlots, &'static str> {
        let index = |slot: &'static str| layout.iter().position(|name| name == slot).ok_or(slot);
        Ok(ManifestSlots {
            len: layout.len(),
            immutable_bindings: index(CAPTURE_MANIFEST_SLOTS[0])?,
            mutable_cells: index(CAPTURE_MANIFEST_SLOTS[1])?,
            references_self: index(CAPTURE_MANIFEST_SLOTS[2])?,
            home_descriptor: index(CAPTURE_MANIFEST_SLOTS[3])?,
            nested_dependencies: index(CAPTURE_MANIFEST_SLOTS[4])?,
            has_non_local_return: index(CAPTURE_MANIFEST_SLOTS[5])?,
        })
    }
}

/// Slot indices of a `CapturePlan` instance, by the corpus class's fields
/// ([`CAPTURE_PLAN_SLOTS`]): where a capture-plan literal puts what (ADR-022 J row 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CapturePlanSlots {
    /// `snapshotting`: the LiteralArray of the snapshot names.
    pub snapshotting: usize,
    /// `borrowing`: an empty LiteralArray.
    pub borrowing: usize,
    /// `allocating`: an empty LiteralArray.
    pub allocating: usize,
    /// `snapshotKey`: the String value of the sorted distinct names.
    pub snapshot_key: usize,
    /// `requestKey`: `nil`.
    pub request_key: usize,
    /// `answering`: `nil`.
    pub answering: usize,
    /// `supervised`: `false`.
    pub supervised: usize,
}

/// Why a `CapturePlan` class's layout cannot hold a capture-plan literal
/// ([`CapturePlanSlots::from_layout`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlanLayoutError {
    /// The layout lacks this field of [`CAPTURE_PLAN_SLOTS`].
    Missing(String),
    /// The layout has this field beyond them, which a plan literal cannot fill.
    Unexpected(String),
}

impl CapturePlanSlots {
    /// The slots of a `CapturePlan` class whose whole instance layout is `layout`, which must be
    /// exactly the fields of [`CAPTURE_PLAN_SLOTS`] in some order — a plan literal sets
    /// every slot of its value; the error names the first field the layout lacks, or the first
    /// it has beyond them.
    pub fn from_layout(layout: &[String]) -> Result<CapturePlanSlots, PlanLayoutError> {
        if let Some(extra) = layout
            .iter()
            .find(|name| !CAPTURE_PLAN_SLOTS.contains(&name.as_str()))
        {
            return Err(PlanLayoutError::Unexpected(extra.clone()));
        }
        let index = |slot: &str| {
            layout
                .iter()
                .position(|name| name == slot)
                .ok_or_else(|| PlanLayoutError::Missing(slot.to_string()))
        };
        Ok(CapturePlanSlots {
            snapshotting: index(CAPTURE_PLAN_SLOTS[0])?,
            borrowing: index(CAPTURE_PLAN_SLOTS[1])?,
            allocating: index(CAPTURE_PLAN_SLOTS[2])?,
            snapshot_key: index(CAPTURE_PLAN_SLOTS[3])?,
            request_key: index(CAPTURE_PLAN_SLOTS[4])?,
            answering: index(CAPTURE_PLAN_SLOTS[5])?,
            supervised: index(CAPTURE_PLAN_SLOTS[6])?,
        })
    }
}

/// The classes and layouts the code lowering ([`CodeLowerer`]) needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CodeClasses {
    /// `Array`.
    pub array: ClassIndex,
    /// `LiteralArray` (ADR-042): array literals and the facets of capture-plan literals.
    pub literal_array: Option<ClassIndex>,
    /// `ByteArray` (bytecodes, byte-array literals).
    pub byte_array: ClassIndex,
    /// `String` (string literals, sources).
    pub string: Option<ClassIndex>,
    /// `LargeInteger`.
    pub large_integer: Option<ClassIndex>,
    /// `Float`.
    pub float: Option<ClassIndex>,
    /// `ScaledDecimal` (D175): scaled-decimal literals.
    pub scaled_decimal: Option<ClassIndex>,
    /// `CompiledMethod`.
    pub compiled_method: Option<ClassIndex>,
    /// `CompiledBlock`.
    pub compiled_block: Option<ClassIndex>,
    /// `CaptureManifest`.
    pub capture_manifest: Option<ClassIndex>,
    /// The manifest slots, when the corpus defines `CaptureManifest`.
    pub manifest_slots: Option<ManifestSlots>,
    /// `CapturePlan` and its slots, when the corpus defines it: capture-plan literals (ADR-022
    /// J row 3).
    pub capture_plan: Option<(ClassIndex, CapturePlanSlots)>,
}

/// Where the binding objects of `Global` and `ClassVariable` literals come from: the boot's
/// maps ([`MapBindings`]) or a loaded image (`crate::live`). A binding that does not exist is
/// `None`; the lowering reports it as an unknown global or class variable — it never creates
/// one.
pub trait Bindings<B: ImageBuilder> {
    /// The binding of the global `name`.
    fn global_binding(&mut self, b: &mut B, name: &str) -> Result<Option<B::Handle>, B::Error>;

    /// The binding of the class variable `name` declared by `class_name`.
    fn class_variable_binding(
        &mut self,
        b: &mut B,
        class_name: &str,
        name: &str,
    ) -> Result<Option<B::Handle>, B::Error>;
}

/// Bindings held in maps (the boot).
pub struct MapBindings<'m, H> {
    /// Global bindings by name.
    pub globals: &'m BTreeMap<String, H>,
    /// Class-variable bindings by declaring class, then name.
    pub class_variables: &'m BTreeMap<String, BTreeMap<String, H>>,
}

impl<B: ImageBuilder> Bindings<B> for MapBindings<'_, B::Handle> {
    fn global_binding(&mut self, _b: &mut B, name: &str) -> Result<Option<B::Handle>, B::Error> {
        Ok(self.globals.get(name).copied())
    }

    fn class_variable_binding(
        &mut self,
        _b: &mut B,
        class_name: &str,
        name: &str,
    ) -> Result<Option<B::Handle>, B::Error> {
        Ok(self
            .class_variables
            .get(class_name)
            .and_then(|variables| variables.get(name))
            .copied())
    }
}

struct Lowering<'a, B: ImageBuilder> {
    plan: &'a BootPlan,
    options: &'a BootOptions,
    b: &'a mut B,
    indices: Vec<(ClassIndex, ClassIndex)>,
    core: Core,
    known: WellKnownObjects<B::Handle>,
    classes: BTreeMap<String, ClassHandles<B::Handle>>,
    subclasses: BTreeMap<String, Vec<String>>,
    global_bindings: BTreeMap<String, B::Handle>,
    class_variable_bindings: BTreeMap<String, BTreeMap<String, B::Handle>>,
    dictionaries: BTreeMap<(String, bool), B::Handle>,
    smalltalk: Option<B::Handle>,
    stats: LowerStats,
}

impl<B: ImageBuilder> Lowering<'_, B> {
    fn run(mut self) -> Res<LowerStats, B> {
        self.create_class_objects()?;
        self.fill_class_objects()?;
        self.complete_well_known_objects()?;
        self.create_method_dictionaries()?;
        self.create_global_bindings()?;
        self.lower_methods()?;
        self.bind_globals()?;
        self.bind_packages()?;
        let special = self.special_objects()?;
        self.b.set_image_root(special)?;
        self.stats.classes = self.plan.classes.len();
        self.stats.globals = self.plan.globals.len();
        Ok(self.stats)
    }

    // ----- small helpers --------------------------------------------------------------

    fn nil(&self) -> B::Handle {
        self.known.nil
    }

    fn boolean(&self, value: bool) -> B::Handle {
        if value {
            self.known.true_object
        } else {
            self.known.false_object
        }
    }

    fn sym(&mut self, name: &str) -> Res<B::Handle, B> {
        Ok(self.b.intern_symbol(name)?)
    }

    fn int(&mut self, value: i64) -> Res<B::Handle, B> {
        Ok(self.b.small_integer(value)?)
    }

    fn set(&mut self, object: B::Handle, index: usize, value: B::Handle) -> Res<(), B> {
        Ok(self.b.set_slot(object, index, value)?)
    }

    fn array(&mut self, len: usize, tag: Tag) -> Res<B::Handle, B> {
        Ok(self
            .b
            .allocate(self.core.array, Format::Pointers, len, tag)?)
    }

    fn array_of(&mut self, items: &[B::Handle], tag: Tag) -> Res<B::Handle, B> {
        let array = self.array(items.len(), tag)?;
        for (i, item) in items.iter().enumerate() {
            self.set(array, i, *item)?;
        }
        Ok(array)
    }

    /// The `DESCRIPTOR` of an abstract value class with constrained fields: a read-only Array
    /// parallel to its instance layout, the constraint Symbol of each field or `nil`, as a
    /// `ValueDescriptor` has them (`mt_values::layout::value_descriptor::CONSTRAINTS`).
    fn field_constraints(
        &mut self,
        layout: &[String],
        constraints: &[(String, String)],
    ) -> Res<B::Handle, B> {
        let mut items = Vec::with_capacity(layout.len());
        for field in layout {
            items.push(match constraints.iter().find(|(f, _)| f == field) {
                Some((_, constraint)) => self.sym(constraint)?,
                None => self.nil(),
            });
        }
        let array = self.array_of(&items, Tag::RUNTIME)?;
        self.b.freeze(array)?;
        Ok(array)
    }

    /// Completes `nil`, `true` and `false` once their classes are declared.
    fn complete_well_known_objects(&mut self) -> Res<(), B> {
        for object in [
            self.known.nil,
            self.known.true_object,
            self.known.false_object,
        ] {
            self.b.complete_pointer_value(object)?;
        }
        Ok(())
    }

    fn symbols_array(&mut self, names: &[String], tag: Tag) -> Res<B::Handle, B> {
        let array = self.array(names.len(), tag)?;
        for (i, name) in names.iter().enumerate() {
            let symbol = self.sym(name)?;
            self.set(array, i, symbol)?;
        }
        Ok(array)
    }

    /// The class side's declarations record of a class (ADR-014 §2; ADR-021 F.1, runtime layout
    /// version 8): an Array of `{ name. form }` pairs, each a read-only two-slot Array of the name
    /// Symbol and the form Symbol — `#var` ([`class_object::FORM_VAR`], the one form the runtime
    /// reads: a cell sealing leaves alone), `#local`, `#dynamic` or `#once` (constant bindings
    /// holding a facility; the rules live in the facilities) —, in record order. The record
    /// itself is runtime-protected (tag 0) until `Smalltalk bootstrapSeal` retags it with the
    /// class side's sealed state.
    fn declarations_record(&mut self, declarations: &[PlannedDeclaration]) -> Res<B::Handle, B> {
        let mut pairs = Vec::with_capacity(declarations.len());
        for declaration in declarations {
            let name = self.sym(&declaration.name)?;
            let form = self.sym(declaration.form.symbol())?;
            let pair = self.array_of(&[name, form], Tag::RUNTIME)?;
            self.b.freeze(pair)?;
            pairs.push(pair);
        }
        self.array_of(&pairs, Tag::RUNTIME)
    }

    fn string(&mut self, text: &str, needed_for: &str) -> Res<B::Handle, B> {
        let class = self.required(self.core.string, "String", needed_for)?;
        self.stats.strings += 1;
        Ok(self.b.value_bytes(class, text.as_bytes())?)
    }

    fn required(
        &self,
        index: Option<ClassIndex>,
        name: &str,
        needed_for: &str,
    ) -> Res<ClassIndex, B> {
        index.ok_or_else(|| LowerError::MissingClass {
            name: name.to_string(),
            needed_for: needed_for.to_string(),
        })
    }

    /// A binding object `[KEY, nil, Unlocked(0)]` in the boot-created shared region: the inline
    /// orec of its `VALUE` starts unlocked at version zero (layout version 7; ADR-019 A.2, D.1).
    fn binding(&mut self, key: &str) -> Res<B::Handle, B> {
        let binding = self.array(global_binding::SLOT_COUNT, SHARED)?;
        let symbol = self.sym(key)?;
        self.set(binding, global_binding::KEY, symbol)?;
        let orec = self.int(global_binding::OREC_UNLOCKED_ZERO)?;
        self.set(binding, global_binding::OREC, orec)?;
        Ok(binding)
    }

    fn handles(&self, class_name: &str) -> ClassHandles<B::Handle> {
        self.classes[class_name]
    }

    // ----- classes --------------------------------------------------------------------

    fn create_class_objects(&mut self) -> Res<(), B> {
        let plan = self.plan;
        for (k, class) in plan.classes.iter().enumerate() {
            let (index, meta_index) = self.indices[k];
            let class_object = self.b.allocate(
                meta_index,
                Format::Pointers,
                class.layout.class_side.len(),
                Tag::RUNTIME,
            )?;
            let metaclass = self.b.allocate(
                self.core.metaclass,
                Format::Pointers,
                self.core.metaclass_slots,
                Tag::RUNTIME,
            )?;
            self.classes.insert(
                class.name.clone(),
                ClassHandles {
                    class: class_object,
                    index,
                    metaclass,
                    meta_index,
                },
            );
            if let Some(superclass) = &class.superclass {
                self.subclasses
                    .entry(superclass.clone())
                    .or_default()
                    .push(class.name.clone());
            }
        }
        Ok(())
    }

    fn fill_class_objects(&mut self) -> Res<(), B> {
        let plan = self.plan;
        let class_class = self.classes.get("Class").map(|h| h.class);
        for class in &plan.classes {
            let h = self.handles(&class.name);
            let superclass = class.superclass.as_deref().map(|s| self.handles(s));
            let name = self.sym(&class.name)?;
            let package = self.sym(&class.package)?;
            let format = format_of(class);
            let subclasses: Vec<ClassHandles<B::Handle>> = self
                .subclasses
                .get(&class.name)
                .map(|names| names.iter().map(|n| self.handles(n)).collect())
                .unwrap_or_default();

            // The class object.
            let value = superclass.map_or(self.nil(), |s| s.class);
            self.set(h.class, class_object::SUPERCLASS, value)?;
            let value = self.int(class_object::encode(
                format,
                class.layout.instance.len() as u32,
            ))?;
            self.set(h.class, class_object::FORMAT, value)?;
            self.set(h.class, class_object::NAME, name)?;
            let value = self.symbols_array(&class.own_slots, Tag::RUNTIME)?;
            self.set(h.class, class_object::INSTANCE_VARIABLE_NAMES, value)?;
            let mut bindings = Vec::with_capacity(class.class_vars.len());
            for variable in &class.class_vars {
                let binding = self.binding(variable)?;
                self.class_variable_bindings
                    .entry(class.name.clone())
                    .or_default()
                    .insert(variable.clone(), binding);
                bindings.push(binding);
            }
            let value = self.array_of(&bindings, Tag::RUNTIME)?;
            self.set(h.class, class_object::CLASS_VARIABLES, value)?;
            let value = match &class.category {
                Some(category) => self.sym(category)?,
                None => self.nil(),
            };
            self.set(h.class, class_object::CATEGORY, value)?;
            let value = match &class.comment {
                Some(comment) => self.string(comment, "class comments")?,
                None => self.nil(),
            };
            self.set(h.class, class_object::COMMENT, value)?;
            let value = self.int(i64::from(h.index.get()))?;
            self.set(h.class, class_object::CLASS_INDEX, value)?;
            let value = self.int(kind_code(class.kind))?;
            self.set(h.class, class_object::KIND, value)?;
            // The record carries the class object before the declaration, so that the
            // descriptor's VALUE_CLASS can name it; the declaration records the descriptor.
            self.b.complete_class_record(h.index, name, h.class)?;
            let descriptor = if class.kind == ClassKind::Value {
                let mut field_symbols = Vec::with_capacity(class.layout.instance.len());
                for field in &class.layout.instance {
                    field_symbols.push(self.sym(field)?);
                }
                let mut key_symbols = Vec::with_capacity(class.equality_key.len());
                for field in &class.equality_key {
                    key_symbols.push(self.sym(field)?);
                }
                let mut constraint_symbols = Vec::with_capacity(class.constraints.len());
                for (field, constraint) in &class.constraints {
                    let field = self.sym(field)?;
                    let constraint = self.sym(constraint)?;
                    constraint_symbols.push((field, constraint));
                }
                let decl = ValueClassDecl {
                    class_index: h.index,
                    name: &class.name,
                    kind: class.kind,
                    fields: &class.layout.instance,
                    own_fields: &class.own_slots,
                    equality_key: &class.equality_key,
                    constraints: &class.constraints,
                    domain: class.domain.as_deref(),
                    format,
                    immediate: class.shape == InstanceShape::Immediate,
                    superclass: superclass.map(|s| s.index),
                    descriptor_class: self.core.value_descriptor,
                    field_symbols: &field_symbols,
                    key_symbols: &key_symbols,
                    constraint_symbols: &constraint_symbols,
                };
                self.stats.value_classes += 1;
                Some(self.b.declare_value_class(&decl)?)
            } else {
                None
            };
            let descriptor = match (&descriptor, &class.escape_schema) {
                (None, Some(schema)) => Some(self.escape_schema(h.class, schema)?),
                _ if class.kind == ClassKind::Abstract && !class.constraints.is_empty() => {
                    Some(self.field_constraints(&class.layout.instance, &class.constraints)?)
                }
                _ => descriptor,
            };
            let value = descriptor.unwrap_or(self.nil());
            self.set(h.class, class_object::DESCRIPTOR, value)?;
            let items: Vec<B::Handle> = subclasses.iter().map(|s| s.class).collect();
            let value = self.array_of(&items, Tag::RUNTIME)?;
            self.set(h.class, class_object::SUBCLASSES, value)?;
            self.set(h.class, class_object::PACKAGE, package)?;
            let value = match &class.domain {
                Some(domain) => self.sym(domain)?,
                None => self.nil(),
            };
            self.set(h.class, class_object::DOMAIN, value)?;
            // ADR-016 §3: the class's own export projection — declared (validated by the
            // plan) or the built-in one of a kernel collection or stream — or `nil`.
            let kernel = crate::projection::kernel_projection_of(&class.name);
            let value = match (&class.export_projection, kernel) {
                (Some(decl), _) => self.export_projection(h.class, Some(decl), None)?,
                (None, Some(kernel)) if self.core.export_projection.is_some() => {
                    self.export_projection(h.class, None, Some(kernel))?
                }
                _ => self.nil(),
            };
            self.set(h.class, class_object::EXPORT_PROJECTION, value)?;

            // The metaclass object.
            let value = superclass
                .map(|s| s.metaclass)
                .or(class_class)
                .unwrap_or(self.nil());
            self.set(h.metaclass, class_object::SUPERCLASS, value)?;
            let value = self.int(class_object::encode(
                Format::Pointers,
                class.layout.class_side.len() as u32,
            ))?;
            self.set(h.metaclass, class_object::FORMAT, value)?;
            let value = self.symbols_array(&class.class_inst_vars, Tag::RUNTIME)?;
            self.set(h.metaclass, class_object::INSTANCE_VARIABLE_NAMES, value)?;
            // The class side's declarations record (ADR-014; ADR-021 F.1, runtime layout
            // version 8): one `{ name. form }` pair per declared form; runtime-protected until
            // the boot phase seals the class side (`Smalltalk bootstrapSeal`).
            let value = self.declarations_record(&class.declarations)?;
            self.set(h.metaclass, class_object::CLASS_SIDE_DECLARATIONS, value)?;
            self.set(h.metaclass, class_object::THIS_CLASS, h.class)?;
            let value = self.int(i64::from(h.meta_index.get()))?;
            self.set(h.metaclass, class_object::CLASS_INDEX, value)?;
            let value = self.int(class_object::KIND_IDENTITY)?;
            self.set(h.metaclass, class_object::KIND, value)?;
            let items: Vec<B::Handle> = subclasses.iter().map(|s| s.metaclass).collect();
            let value = self.array_of(&items, Tag::RUNTIME)?;
            self.set(h.metaclass, class_object::SUBCLASSES, value)?;
            self.set(h.metaclass, class_object::PACKAGE, package)?;
            let meta_name = self.sym(&format!("{} class", class.name))?;
            self.b
                .complete_class_record(h.meta_index, meta_name, h.metaclass)?;
        }
        Ok(())
    }

    /// A read-only identity array: filled, then tagged `VALUE`.
    fn frozen_array_of(&mut self, items: &[B::Handle]) -> Res<B::Handle, B> {
        let array = self.array_of(items, Tag::RUNTIME)?;
        self.b.freeze(array)?;
        Ok(array)
    }

    /// Lowers a STON literal of a class header into a value or read-only array.
    fn ston(&mut self, value: &StonValue) -> Res<B::Handle, B> {
        match value {
            StonValue::Nil => Ok(self.nil()),
            StonValue::True => Ok(self.boolean(true)),
            StonValue::False => Ok(self.boolean(false)),
            StonValue::Integer(i) => self.int(*i),
            StonValue::String(text) => self.string(text, "escape-schema defaults"),
            StonValue::Symbol(name) => self.sym(name),
            StonValue::Array(items) => {
                let mut lowered = Vec::with_capacity(items.len());
                for item in items {
                    lowered.push(self.ston(item)?);
                }
                self.frozen_array_of(&lowered)
            }
            StonValue::Dictionary(pairs) => {
                let mut lowered = Vec::with_capacity(pairs.len());
                for (key, value) in pairs {
                    let key = self.ston(key)?;
                    let value = self.ston(value)?;
                    lowered.push(self.frozen_array_of(&[key, value])?);
                }
                self.frozen_array_of(&lowered)
            }
        }
    }

    /// The `ExceptionEscapeSchema` instance of an exception class (see the module doc).
    fn escape_schema(
        &mut self,
        class_object: B::Handle,
        schema: &EscapeSchema,
    ) -> Res<B::Handle, B> {
        let class = self.required(
            self.core.escape_schema,
            "ExceptionEscapeSchema",
            "escape schemas",
        )?;
        let slots = self
            .core
            .escape_schema_slots
            .ok_or_else(|| LowerError::MissingClass {
                name: "ExceptionEscapeSchema".to_string(),
                needed_for: "escape schemas".to_string(),
            })?;
        let object = self
            .b
            .allocate(class, Format::Pointers, slots.len, Tag::RUNTIME)?;
        self.set(object, slots.exception_class, class_object)?;
        let value = self.sym(&schema.tag)?;
        self.set(object, slots.tag_name, value)?;
        let value = self.int(ESCAPE_SCHEMA_VERSION)?;
        self.set(object, slots.version, value)?;
        let value = match &schema.delivery {
            Some(delivery) => self.sym(delivery)?,
            None => self.nil(),
        };
        self.set(object, slots.delivery, value)?;
        let value = self.symbol_pairs(&schema.fields)?;
        self.set(object, slots.fields, value)?;
        let mut omissions = Vec::with_capacity(schema.omitting.len());
        for (name, default) in &schema.omitting {
            let name = self.sym(name)?;
            let default = self.ston(default)?;
            omissions.push(self.frozen_array_of(&[name, default])?);
        }
        let value = self.frozen_array_of(&omissions)?;
        self.set(object, slots.omissions, value)?;
        let value = match schema.causal_limit {
            Some(limit) => self.int(i64::from(limit))?,
            None => self.nil(),
        };
        self.set(object, slots.causal_limit, value)?;
        let value = match &schema.resumption {
            Some(kind) => self.sym(kind)?,
            None => self.nil(),
        };
        self.set(object, slots.resumption, value)?;
        let value = self.symbol_pairs(&schema.summary)?;
        self.set(object, slots.summary, value)?;
        self.b.freeze(object)?;
        self.stats.escape_schemas += 1;
        Ok(object)
    }

    /// A read-only Array of read-only pairs of Symbols.
    fn symbol_pairs(&mut self, pairs: &[(String, String)]) -> Res<B::Handle, B> {
        let mut lowered = Vec::with_capacity(pairs.len());
        for (name, value) in pairs {
            let name = self.sym(name)?;
            let value = self.sym(value)?;
            lowered.push(self.frozen_array_of(&[name, value])?);
        }
        self.frozen_array_of(&lowered)
    }

    /// The `ExportProjection` of a class (ADR-016 §3; see the module doc): a declared one from
    /// the header, or the built-in one named `kernel`. A fresh read-only identity object, whose
    /// identity is the projection's nominal tag.
    fn export_projection(
        &mut self,
        class_object: B::Handle,
        decl: Option<&ExportProjectionDecl>,
        kernel: Option<&str>,
    ) -> Res<B::Handle, B> {
        use mt_core::layout::export_projection as ep;
        let class = self.required(
            self.core.export_projection,
            "ExportProjection",
            "export projections",
        )?;
        let object = self
            .b
            .allocate(class, Format::Pointers, ep::SLOT_COUNT, Tag::RUNTIME)?;
        self.set(object, ep::PROJECTED_CLASS, class_object)?;
        let value = self.int(crate::projection::EXPORT_PROJECTION_VERSION)?;
        self.set(object, ep::VERSION, value)?;
        let mut fields = Vec::new();
        for (name, kind) in decl.map_or(&[][..], |d| &d.fields[..]) {
            let name = self.sym(name)?;
            let kind = self.sym(kind)?;
            fields.push(self.frozen_array_of(&[name, kind])?);
        }
        let value = self.frozen_array_of(&fields)?;
        self.set(object, ep::FIELDS, value)?;
        let value = match kernel {
            Some(kernel) => self.sym(kernel)?,
            None => self.nil(),
        };
        self.set(object, ep::KERNEL, value)?;
        for (slot, name) in [
            (ep::DEPTH_LIMIT, "depth"),
            (ep::NODE_LIMIT, "nodes"),
            (ep::BYTE_LIMIT, "bytes"),
            (ep::SEQUENCE_LIMIT, "sequenceLength"),
        ] {
            let limit = decl.and_then(|d| d.limits.iter().find(|(n, _)| n == name));
            let value = match limit {
                Some((_, limit)) => self.int(*limit)?,
                None => self.nil(),
            };
            self.set(object, slot, value)?;
        }
        self.b.freeze(object)?;
        self.stats.export_projections += 1;
        Ok(object)
    }

    fn create_method_dictionaries(&mut self) -> Res<(), B> {
        let plan = self.plan;
        let mut counts: BTreeMap<(&str, bool), usize> = BTreeMap::new();
        for m in &plan.methods {
            *counts
                .entry((m.class_name.as_str(), m.class_side))
                .or_default() += 1;
        }
        for class in &plan.classes {
            let h = self.handles(&class.name);
            for class_side in [false, true] {
                let size = counts
                    .get(&(class.name.as_str(), class_side))
                    .copied()
                    .unwrap_or(0);
                let dictionary = method_dictionary_for(&mut *self.b, self.core.array, size)?;
                let owner = if class_side { h.metaclass } else { h.class };
                self.set(owner, class_object::METHOD_DICTIONARY, dictionary)?;
                self.dictionaries
                    .insert((class.name.clone(), class_side), dictionary);
            }
        }
        Ok(())
    }

    fn create_global_bindings(&mut self) -> Res<(), B> {
        let plan = self.plan;
        for name in &plan.globals {
            let binding = self.binding(name)?;
            self.global_bindings.insert(name.clone(), binding);
        }
        Ok(())
    }

    fn bind_globals(&mut self) -> Res<(), B> {
        let plan = self.plan;
        for class in &plan.classes {
            let binding = self.global_bindings[&class.name];
            let value = self.handles(&class.name).class;
            self.set(binding, global_binding::VALUE, value)?;
        }
        for (global, class_name) in &plan.global_instances {
            let binding = self.global_bindings.get(global).copied().ok_or_else(|| {
                LowerError::UnknownGlobal {
                    method: "#globals".to_string(),
                    name: global.clone(),
                }
            })?;
            let class = plan
                .class(class_name)
                .ok_or_else(|| LowerError::MissingClass {
                    name: class_name.clone(),
                    needed_for: format!("the global {global}"),
                })?;
            if class.kind != ClassKind::Identity {
                return Err(LowerError::ValueGlobal {
                    global: global.clone(),
                    class: class_name.clone(),
                });
            }
            let format = format_of(class);
            let h = self.handles(class_name);
            let instance = self.b.allocate(
                h.index,
                format,
                // An ephemeron's named slots too (ADR-023 A.6, D.1; slice WS-W2.2).
                if matches!(format, Format::Pointers | Format::Ephemeron) {
                    class.layout.instance.len()
                } else {
                    0
                },
                SHARED,
            )?;
            self.set(binding, global_binding::VALUE, instance)?;
            if global == "Smalltalk" {
                self.smalltalk = Some(instance);
            }
        }
        Ok(())
    }

    /// Binds the package records (ADR-021 C.1; see the module documentation): one `Package`
    /// value per manifest of [`BootPlan::package_records`], in load order, in a read-only Array
    /// stored as the VALUE of `SystemDictionary`'s class variable `Packages`. Nothing when the
    /// corpus has no class `Package`.
    fn bind_packages(&mut self) -> Res<(), B> {
        let plan = self.plan;
        let Some(package_class) = plan.class("Package") else {
            return Ok(());
        };
        let layout = &package_class.layout.instance;
        let mut slots = [0usize; PACKAGE_SLOTS.len()];
        for (slot, field) in slots.iter_mut().zip(PACKAGE_SLOTS) {
            *slot = layout
                .iter()
                .position(|name| name == field)
                .ok_or_else(|| LowerError::MissingSlot {
                    class: package_class.name.clone(),
                    slot: field.to_string(),
                })?;
        }
        let binding = self
            .class_variable_bindings
            .get("SystemDictionary")
            .and_then(|variables| variables.get(PACKAGES_CLASS_VARIABLE))
            .copied()
            .ok_or_else(|| LowerError::UnknownClassVariable {
                method: "Smalltalk packages".to_string(),
                class: "SystemDictionary".to_string(),
                name: PACKAGES_CLASS_VARIABLE.to_string(),
            })?;
        let h = self.handles(&package_class.name);
        let mut records = Vec::with_capacity(plan.package_records.len());
        for package in &plan.package_records {
            let record = self.b.allocate_value(h.index, layout.len())?;
            let value = self.sym(&package.name)?;
            self.set(record, slots[0], value)?;
            let mut requires = Vec::with_capacity(package.requires.len());
            for required in &package.requires {
                requires.push(self.sym(required)?);
            }
            let value = self.frozen_array_of(&requires)?;
            self.set(record, slots[1], value)?;
            let value = self.sym(package.temporaries.symbol())?;
            self.set(record, slots[2], value)?;
            let value = self.sym(package.class_variables.symbol())?;
            self.set(record, slots[3], value)?;
            let value = match &package.comment {
                Some(comment) => self.string(comment, "package comments")?,
                None => self.nil(),
            };
            self.set(record, slots[4], value)?;
            self.b.complete_pointer_value(record)?;
            records.push(record);
        }
        let value = self.frozen_array_of(&records)?;
        self.set(binding, global_binding::VALUE, value)?;
        Ok(())
    }

    // ----- methods --------------------------------------------------------------------

    fn lower_methods(&mut self) -> Res<(), B> {
        let plan = self.plan;
        let classes = self.core.code_classes();
        for planned in &plan.methods {
            let mark = self.b.mark();
            let h = self.handles(&planned.class_name);
            let owner = if planned.class_side {
                h.metaclass
            } else {
                h.class
            };
            let source = self
                .options
                .include_sources
                .then_some(planned.source.as_str());
            let (method, code_stats) = {
                let mut bindings = MapBindings {
                    globals: &self.global_bindings,
                    class_variables: &self.class_variable_bindings,
                };
                let mut code = CodeLowerer::new(&mut *self.b, &mut bindings, classes, self.known);
                let method =
                    code.lower_method(&planned.method, owner, source, planned.category.as_deref())?;
                (method, code.stats())
            };
            self.stats.add_code(&code_stats);
            let selector = self.sym(&planned.selector)?;
            let dictionary = *self
                .dictionaries
                .get(&(planned.class_name.clone(), planned.class_side))
                .expect("every planned method belongs to a planned class");
            self.b.add_method(dictionary, selector, method)?;
            self.b.release_to(mark);
            self.stats.methods += 1;
        }
        Ok(())
    }

    // ----- the image root -------------------------------------------------------------

    fn special_objects(&mut self) -> Res<B::Handle, B> {
        let plan = self.plan;
        let special = self.array(special_objects::COUNT, Tag::RUNTIME)?;
        let (nil, t, f) = (self.nil(), self.boolean(true), self.boolean(false));
        self.set(special, special_objects::NIL, nil)?;
        self.set(special, special_objects::TRUE, t)?;
        self.set(special, special_objects::FALSE, f)?;
        let smalltalk = self.smalltalk.unwrap_or(nil);
        self.set(special, special_objects::SMALLTALK, smalltalk)?;
        self.set(special, special_objects::ENTRY_POINT, nil)?;

        // Class table: class objects at 0..n, metaclass objects at n..2n.
        let n = plan.classes.len();
        let table = self.array(2 * n, Tag::RUNTIME)?;
        for (k, class) in plan.classes.iter().enumerate() {
            let h = self.handles(&class.name);
            self.set(table, k, h.class)?;
            self.set(table, n + k, h.metaclass)?;
        }
        self.set(special, special_objects::CLASS_TABLE, table)?;

        // Special selectors.
        let selectors = self.array(SpecialSelector::ALL.len(), Tag::RUNTIME)?;
        for (i, selector) in SpecialSelector::ALL.iter().enumerate() {
            let symbol = self.sym(selector.selector())?;
            self.set(selectors, i, symbol)?;
        }
        self.set(special, special_objects::SPECIAL_SELECTORS, selectors)?;

        // Well-known classes.
        let well_known = self.array(well_known_classes::COUNT, Tag::RUNTIME)?;
        for (i, name) in well_known_classes::NAMES.iter().enumerate() {
            let value = self.classes.get(*name).map_or(nil, |h| h.class);
            self.set(well_known, i, value)?;
        }
        self.set(special, special_objects::WELL_KNOWN_CLASSES, well_known)?;

        // Globals table.
        let globals = self.array(globals_table::SLOT_COUNT, SHARED)?;
        let capacity = table_capacity(plan.globals.len());
        let keys = self.array(capacity, SHARED)?;
        let bindings = self.array(capacity, SHARED)?;
        for (i, name) in plan.globals.iter().enumerate() {
            let key = self.sym(name)?;
            self.set(keys, i, key)?;
            let binding = self.global_bindings[name];
            self.set(bindings, i, binding)?;
        }
        self.set(globals, globals_table::KEYS, keys)?;
        self.set(globals, globals_table::BINDINGS, bindings)?;
        let size = self.int(plan.globals.len() as i64)?;
        self.set(globals, globals_table::SIZE, size)?;
        self.set(special, special_objects::GLOBALS, globals)?;

        // Symbol table, last: nothing interns a symbol after this point.
        let symbols = self.b.interned_symbols()?;
        self.stats.symbols = symbols.len();
        let table = self.array(symbol_table::SLOT_COUNT, Tag::RUNTIME)?;
        // Hashed (ADR-038 B; slice WS-S1): each Symbol placed by its own hash, inserted in the
        // names' byte order into a table of the rehash rule's length, so that two builds of one
        // corpus place them alike.
        let slots = mt_heap::symbols::slots_for(symbols.len());
        let array = self.array(slots, Tag::RUNTIME)?;
        let hashes = self.b.symbol_hashes(&symbols)?;
        for (symbol, at) in symbols.iter().zip(mt_heap::symbols::places(hashes, slots)) {
            self.set(array, at, *symbol)?;
        }
        self.set(table, symbol_table::SYMBOLS, array)?;
        let size = self.int(symbols.len() as i64)?;
        self.set(table, symbol_table::SIZE, size)?;
        let none = self.int(0)?;
        self.set(table, symbol_table::TOMBSTONES, none)?;
        self.set(special, special_objects::SYMBOL_TABLE, table)?;
        Ok(special)
    }
}

fn required<E>(
    index: Option<ClassIndex>,
    name: &str,
    needed_for: &str,
) -> Result<ClassIndex, LowerError<E>> {
    index.ok_or_else(|| LowerError::MissingClass {
        name: name.to_string(),
        needed_for: needed_for.to_string(),
    })
}

/// A literal being lowered in which literals nest.
enum Nesting<'m, H> {
    /// A literal array: its elements so far.
    Array {
        items: std::slice::Iter<'m, Literal>,
        elements: Vec<H>,
    },
    /// A block: its object, how many of its literals are in it, and its nested blocks' manifests.
    Block {
        compiled: &'m CompiledBlock,
        object: H,
        filled: usize,
        manifests: Vec<H>,
    },
}

/// Lowers compiled methods and their blocks into a builder: the one code path of the boot
/// ([`lower_plan`]) and of run-time compilation (`crate::live`), so that both produce the
/// layouts described in this module.
pub struct CodeLowerer<'a, B: ImageBuilder> {
    b: &'a mut B,
    bindings: &'a mut dyn Bindings<B>,
    classes: CodeClasses,
    known: WellKnownObjects<B::Handle>,
    stats: LowerStats,
}

impl<'a, B: ImageBuilder> CodeLowerer<'a, B> {
    /// A lowerer over `b`, resolving binding literals through `bindings`.
    pub fn new(
        b: &'a mut B,
        bindings: &'a mut dyn Bindings<B>,
        classes: CodeClasses,
        known: WellKnownObjects<B::Handle>,
    ) -> Self {
        Self {
            b,
            bindings,
            classes,
            known,
            stats: LowerStats::default(),
        }
    }

    /// The counts of everything lowered so far (blocks, literal arrays, large integers,
    /// floats, scaled decimals, strings).
    pub fn stats(&self) -> LowerStats {
        self.stats
    }

    /// The builder.
    pub fn builder(&mut self) -> &mut B {
        self.b
    }

    fn nil(&self) -> B::Handle {
        self.known.nil
    }

    fn boolean(&self, value: bool) -> B::Handle {
        if value {
            self.known.true_object
        } else {
            self.known.false_object
        }
    }

    fn sym(&mut self, name: &str) -> Res<B::Handle, B> {
        Ok(self.b.intern_symbol(name)?)
    }

    fn int(&mut self, value: i64) -> Res<B::Handle, B> {
        Ok(self.b.small_integer(value)?)
    }

    fn set(&mut self, object: B::Handle, index: usize, value: B::Handle) -> Res<(), B> {
        Ok(self.b.set_slot(object, index, value)?)
    }

    /// The Integer `value` as a SmallInteger or a LargeInteger value (a part of a
    /// scaled-decimal literal).
    fn integer_handle(&mut self, value: &mt_values::Integer) -> Res<B::Handle, B> {
        if let Some(v) = value.to_i64().filter(|v| Oop::fits_small_integer(*v)) {
            return self.int(v);
        }
        let class = required(
            self.classes.large_integer,
            "LargeInteger",
            "scaled-decimal literals beyond the SmallInteger range",
        )?;
        self.stats.large_integers += 1;
        Ok(self.b.value_bytes(class, &value.to_le_twos_complement())?)
    }

    fn array(&mut self, len: usize, tag: Tag) -> Res<B::Handle, B> {
        Ok(self
            .b
            .allocate(self.classes.array, Format::Pointers, len, tag)?)
    }

    fn array_of(&mut self, items: &[B::Handle], tag: Tag) -> Res<B::Handle, B> {
        let array = self.array(items.len(), tag)?;
        for (i, item) in items.iter().enumerate() {
            self.set(array, i, *item)?;
        }
        Ok(array)
    }

    /// A read-only identity array: filled, then tagged `VALUE`.
    fn frozen_array_of(&mut self, items: &[B::Handle]) -> Res<B::Handle, B> {
        let array = self.array_of(items, Tag::RUNTIME)?;
        self.b.freeze(array)?;
        Ok(array)
    }

    fn string(&mut self, text: &str, needed_for: &str) -> Res<B::Handle, B> {
        let class = required(self.classes.string, "String", needed_for)?;
        self.stats.strings += 1;
        Ok(self.b.value_bytes(class, text.as_bytes())?)
    }

    /// Lowers `m` as a method of the class or metaclass object `owner` (its `CLASS` slot).
    /// `source` is stored in `SOURCE` when given; without it the blocks' `SOURCE` spans are
    /// `nil` too. `category` is the method's protocol (`{ #category : ... }`), interned into
    /// `CATEGORY`; `None` stores `nil` (doits).
    pub fn lower_method(
        &mut self,
        m: &CompiledMethod,
        owner: B::Handle,
        source: Option<&str>,
        category: Option<&str>,
    ) -> Res<B::Handle, B> {
        let reference = m.reference();
        let class = required(
            self.classes.compiled_method,
            "CompiledMethod",
            "compiled methods",
        )?;
        let object = self.b.allocate(
            class,
            Format::CompiledCode,
            method::LITERALS_START + m.literals.len(),
            Tag::RUNTIME,
        )?;
        let value = self.int(i64::from(m.num_args))?;
        self.set(object, method::NUM_ARGS, value)?;
        let value = self.int(i64::from(m.num_temps))?;
        self.set(object, method::NUM_TEMPS, value)?;
        let value = self.int(i64::from(m.max_stack))?;
        self.set(object, method::MAX_STACK, value)?;
        let value = self.sym(&m.selector)?;
        self.set(object, method::SELECTOR, value)?;
        self.set(object, method::CLASS, owner)?;
        let value = match &m.primitive {
            Some(primitive) => self.primitive_declaration(primitive, &m.temps)?,
            None => self.nil(),
        };
        self.set(object, method::PRIMITIVE, value)?;
        let value = self.b.value_bytes(self.classes.byte_array, &m.bytecodes)?;
        self.set(object, method::BYTECODES, value)?;
        let value = self.temps_array(&m.temps)?;
        self.set(object, method::TEMPS, value)?;
        let value = if m.pragmas.is_empty() {
            self.nil()
        } else {
            self.pragmas_array(&m.pragmas, object, &reference, source.is_some())?
        };
        self.set(object, method::PRAGMAS, value)?;
        let value = match source {
            Some(text) => self.string(text, "method sources")?,
            None => self.nil(),
        };
        self.set(object, method::SOURCE, value)?;
        let value = match category {
            Some(name) => self.sym(name)?,
            None => self.nil(),
        };
        self.set(object, method::CATEGORY, value)?;
        for (i, literal) in m.literals.iter().enumerate() {
            let value = self.literal(literal, object, &reference, source.is_some())?;
            self.set(object, method::LITERALS_START + i, value)?;
        }
        Ok(object)
    }

    /// Allocates the object of a nested block and fills its header; its literals and its manifest
    /// follow ([`Self::literal`]).
    fn open_block(
        &mut self,
        compiled: &CompiledBlock,
        home: B::Handle,
        with_source: bool,
    ) -> Res<B::Handle, B> {
        let class = required(self.classes.compiled_block, "CompiledBlock", "blocks")?;
        let object = self.b.allocate(
            class,
            Format::CompiledCode,
            block::LITERALS_START + compiled.literals.len(),
            Tag::RUNTIME,
        )?;
        let value = self.int(i64::from(compiled.num_args))?;
        self.set(object, block::NUM_ARGS, value)?;
        let value = self.int(i64::from(compiled.num_temps))?;
        self.set(object, block::NUM_TEMPS, value)?;
        let value = self.int(i64::from(compiled.max_stack))?;
        self.set(object, block::MAX_STACK, value)?;
        self.set(object, block::HOME_METHOD, home)?;
        let value = self.int(i64::from(compiled.home_depth))?;
        self.set(object, block::HOME_DEPTH, value)?;
        let value = self.boolean(compiled.contains_lexical_nlr);
        self.set(object, block::CONTAINS_NLR, value)?;
        let value = self
            .b
            .value_bytes(self.classes.byte_array, &compiled.bytecodes)?;
        self.set(object, block::BYTECODES, value)?;
        let value = self.temps_array(&compiled.temps)?;
        self.set(object, block::TEMPS, value)?;
        let value = if with_source {
            let start = self.int(compiled.source_span.start as i64)?;
            let end = self.int(compiled.source_span.end as i64)?;
            self.array_of(&[start, end], Tag::RUNTIME)?
        } else {
            self.nil()
        };
        self.set(object, block::SOURCE, value)?;
        let value = self.nil();
        self.set(object, block::RESERVED, value)?;
        Ok(object)
    }

    fn manifest(&mut self, manifest: &CaptureManifest, nested: &[B::Handle]) -> Res<B::Handle, B> {
        let class = required(
            self.classes.capture_manifest,
            "CaptureManifest",
            "block manifests",
        )?;
        let slots = self
            .classes
            .manifest_slots
            .ok_or_else(|| LowerError::MissingClass {
                name: "CaptureManifest".to_string(),
                needed_for: "block manifests".to_string(),
            })?;
        let object = self
            .b
            .allocate(class, Format::Pointers, slots.len, Tag::RUNTIME)?;
        let value = self.entries(&manifest.entries, CaptureKind::ImmutableBinding)?;
        self.set(object, slots.immutable_bindings, value)?;
        let value = self.entries(&manifest.entries, CaptureKind::MutableCell)?;
        self.set(object, slots.mutable_cells, value)?;
        let value = self.boolean(manifest.references_self());
        self.set(object, slots.references_self, value)?;
        let home = &manifest.home_descriptor;
        let class_name = self.sym(&home.class_name)?;
        let selector = self.sym(&home.selector)?;
        let depth = self.int(i64::from(home.depth))?;
        let has_nlr = self.boolean(home.has_non_local_return);
        let value = self.frozen_array_of(&[class_name, selector, depth, has_nlr])?;
        self.set(object, slots.home_descriptor, value)?;
        let value = self.frozen_array_of(nested)?;
        self.set(object, slots.nested_dependencies, value)?;
        let value = self.boolean(home.has_non_local_return);
        self.set(object, slots.has_non_local_return, value)?;
        self.b.freeze(object)?;
        Ok(object)
    }

    fn entries(&mut self, entries: &[CaptureEntry], kind: CaptureKind) -> Res<B::Handle, B> {
        let mut items = Vec::new();
        for entry in entries.iter().filter(|e| e.kind == kind) {
            let name = self.sym(&entry.name)?;
            let level = self.int(i64::from(entry.scope_level))?;
            let index = self.int(i64::from(entry.index))?;
            items.push(self.frozen_array_of(&[name, level, index])?);
        }
        self.frozen_array_of(&items)
    }

    fn temps_array(&mut self, temps: &[TempDecl]) -> Res<B::Handle, B> {
        let array = self.array(temps.len(), Tag::RUNTIME)?;
        for (i, temp) in temps.iter().enumerate() {
            let name = self.sym(&temp.name)?;
            let kind = self.sym(temp.kind.label())?;
            let pair = self.array_of(&[name, kind], Tag::RUNTIME)?;
            self.set(array, i, pair)?;
        }
        Ok(array)
    }

    fn pragmas_array(
        &mut self,
        pragmas: &[PragmaDecl],
        home: B::Handle,
        reference: &str,
        with_source: bool,
    ) -> Res<B::Handle, B> {
        let array = self.array(pragmas.len(), Tag::RUNTIME)?;
        for (i, pragma) in pragmas.iter().enumerate() {
            let selector = self.sym(&pragma.selector)?;
            // The arguments are literal data the corpus reads (`CompiledMethod >> pragmaAt:`),
            // so they are a read-only Array, not a protected runtime table.
            let arguments = self.array(pragma.arguments.len(), Tag::RUNTIME)?;
            for (j, argument) in pragma.arguments.iter().enumerate() {
                let value = self.literal(argument, home, reference, with_source)?;
                self.set(arguments, j, value)?;
            }
            self.b.freeze(arguments)?;
            let pair = self.array_of(&[selector, arguments], Tag::RUNTIME)?;
            self.set(array, i, pair)?;
        }
        Ok(array)
    }

    fn primitive_declaration(
        &mut self,
        primitive: &PrimitiveDecl,
        temps: &[TempDecl],
    ) -> Res<B::Handle, B> {
        let name = self.sym(&primitive.name)?;
        let module = match &primitive.module {
            Some(module) => self.sym(module)?,
            None => self.nil(),
        };
        let effect = self.sym(primitive.effect.symbol())?;
        let error_index = primitive
            .error_variable
            .as_ref()
            .and_then(|variable| temps.iter().position(|t| t.name == *variable));
        let error = match error_index {
            Some(index) => self.int(index as i64)?,
            None => self.nil(),
        };
        self.array_of(&[name, module, effect, error], Tag::RUNTIME)
    }

    /// The completed LiteralArray of `elements` (§1.11; ADR-042 D).
    fn literal_array_of(&mut self, elements: &[B::Handle]) -> Res<B::Handle, B> {
        let class = required(self.classes.literal_array, "LiteralArray", "array literals")?;
        let array = self.b.allocate_value(class, elements.len())?;
        for (i, element) in elements.iter().enumerate() {
            self.set(array, i, *element)?;
        }
        self.b.complete_pointer_value(array)?;
        Ok(array)
    }

    /// A capture-plan literal (ADR-022 J row 3; slice WS-B8.1): the completed `CapturePlan`
    /// value `CapturePlan snapshotting: names` answers for a literal `names` — the LiteralArray of
    /// the name Symbols, one empty LiteralArray for the empty facets (the snapshot facet too when
    /// `names` is empty; ADR-042 D), the key String of the sorted names, no request key, no answer
    /// plan, not supervised —, built once, here (see the module documentation, "Compiled code").
    fn capture_plan(&mut self, names: &[String]) -> Res<B::Handle, B> {
        let (class, slots) = self
            .classes
            .capture_plan
            .ok_or_else(|| LowerError::MissingClass {
                name: "CapturePlan".to_string(),
                needed_for: "capture-plan literals (a literal under: plan, ADR-022 J row 3)"
                    .to_string(),
            })?;
        let mut symbols = Vec::with_capacity(names.len());
        for name in names {
            symbols.push(self.sym(name)?);
        }
        let empty = self.literal_array_of(&[])?;
        let snapshotting = if symbols.is_empty() {
            empty
        } else {
            self.literal_array_of(&symbols)?
        };
        // `CapturePlan class >> keyOf:`: the distinct names in ascending order (Symbol `<=`
        // compares code points, which byte order of UTF-8 is) separated by one space.
        let mut sorted: Vec<&str> = names.iter().map(String::as_str).collect();
        sorted.sort_unstable();
        let key = self.string(&sorted.join(" "), "capture-plan literals")?;
        let plan = self.b.allocate_value(class, CAPTURE_PLAN_SLOTS.len())?;
        self.set(plan, slots.snapshotting, snapshotting)?;
        self.set(plan, slots.borrowing, empty)?;
        self.set(plan, slots.allocating, empty)?;
        self.set(plan, slots.snapshot_key, key)?;
        let nil = self.nil();
        self.set(plan, slots.request_key, nil)?;
        self.set(plan, slots.answering, nil)?;
        self.set(plan, slots.supervised, self.boolean(false))?;
        self.b.complete_pointer_value(plan)?;
        self.stats.capture_plans += 1;
        Ok(plan)
    }

    /// Lowers a literal and what nests in it, blocks and literal arrays, depth first in literal
    /// order: the elements before their array (§1.11, ADR-042), a block's literals before its
    /// manifest. What nests takes a turn of this loop, not a native frame.
    fn literal(
        &mut self,
        literal: &Literal,
        home: B::Handle,
        reference: &str,
        with_source: bool,
    ) -> Res<B::Handle, B> {
        let mut open: Vec<Nesting<'_, B::Handle>> = Vec::new();
        let mut next = literal;
        loop {
            // Answered by the first literal after which nothing is left to do at its level.
            let mut done = match next {
                Literal::Array(items) => {
                    self.stats.literal_arrays += 1;
                    open.push(Nesting::Array {
                        items: items.iter(),
                        elements: Vec::with_capacity(items.len()),
                    });
                    None
                }
                Literal::Block(compiled) => {
                    open.push(Nesting::Block {
                        compiled,
                        object: self.open_block(compiled, home, with_source)?,
                        filled: 0,
                        manifests: Vec::new(),
                    });
                    None
                }
                flat => Some(self.flat_literal(flat, reference)?),
            };
            next = loop {
                let Some(innermost) = open.last_mut() else {
                    match done {
                        Some(value) => return Ok(value),
                        None => unreachable!("a level closes with its value"),
                    }
                };
                match innermost {
                    Nesting::Array { items, elements } => {
                        elements.extend(done.take());
                        if let Some(item) = items.next() {
                            break item;
                        }
                        let elements = std::mem::take(elements);
                        done = Some(self.literal_array_of(&elements)?);
                    }
                    Nesting::Block {
                        compiled,
                        object,
                        filled,
                        manifests,
                    } => {
                        let object = *object;
                        if let Some(value) = done.take() {
                            self.set(object, block::LITERALS_START + *filled, value)?;
                            if matches!(compiled.literals[*filled], Literal::Block(_)) {
                                manifests.push(self.b.slot(value, block::MANIFEST)?);
                            }
                            *filled += 1;
                        }
                        if let Some(literal) = compiled.literals.get(*filled) {
                            break literal;
                        }
                        let manifests = std::mem::take(manifests);
                        let manifest = self.manifest(&compiled.manifest, &manifests)?;
                        self.set(object, block::MANIFEST, manifest)?;
                        self.stats.blocks += 1;
                        done = Some(object);
                    }
                }
                open.pop();
            };
        }
    }

    /// Lowers a literal in which none nests.
    fn flat_literal(&mut self, literal: &Literal, reference: &str) -> Res<B::Handle, B> {
        match literal {
            Literal::Integer { text, value } => {
                if let Some(v) = value.filter(|v| Oop::fits_small_integer(*v)) {
                    return self.int(v);
                }
                let number = match value {
                    Some(v) => BigInt::from_i64(*v),
                    None => {
                        BigInt::parse_literal(text).ok_or_else(|| LowerError::IntegerLiteral {
                            method: reference.to_string(),
                            text: text.clone(),
                        })?
                    }
                };
                if let Some(v) = number.to_i64().filter(|v| Oop::fits_small_integer(*v)) {
                    return self.int(v);
                }
                let class = required(
                    self.classes.large_integer,
                    "LargeInteger",
                    "integer literals beyond the SmallInteger range",
                )?;
                self.stats.large_integers += 1;
                Ok(self.b.value_bytes(class, &number.to_twos_complement_le())?)
            }
            Literal::Float { value, .. } => {
                let class = required(self.classes.float, "Float", "float literals")?;
                self.stats.floats += 1;
                Ok(self
                    .b
                    .value_words(class, &[mt_values::canonical_float_bits(*value)])?)
            }
            Literal::ScaledDecimal { text, scale } => {
                // §1.8.4 as D175 revised it: the literal's exact value and scale.
                let class = required(
                    self.classes.scaled_decimal,
                    "ScaledDecimal",
                    "scaled-decimal literals",
                )?;
                let unsupported = || LowerError::UnsupportedLiteral {
                    method: reference.to_string(),
                    literal: text.clone(),
                };
                let (num, den, scale) = scaled_decimal_value(text, *scale)
                    .and_then(|(n, d, s)| i64::try_from(s).ok().map(|s| (n, d, s)))
                    .ok_or_else(unsupported)?;
                let num = self.integer_handle(&num)?;
                let den = self.integer_handle(&den)?;
                let value = self.b.allocate_value(class, SCALED_DECIMAL_SLOTS.len())?;
                self.set(value, 0, num)?;
                self.set(value, 1, den)?;
                let scale = self.int(scale)?;
                self.set(value, 2, scale)?;
                self.b.complete_pointer_value(value)?;
                self.stats.scaled_decimals += 1;
                Ok(value)
            }
            Literal::String(text) => self.string(text, "string literals"),
            Literal::Symbol(name) => self.sym(name),
            Literal::Character(c) => Ok(self.b.character(*c)?),
            Literal::Array(_) | Literal::Block(_) => unreachable!("a level of its own"),
            Literal::CapturePlan(names) => self.capture_plan(names),
            Literal::ByteArray(bytes) => Ok(self.b.value_bytes(self.classes.byte_array, bytes)?),
            Literal::Nil => Ok(self.nil()),
            Literal::True => Ok(self.boolean(true)),
            Literal::False => Ok(self.boolean(false)),
            Literal::Global(name) => self.bindings.global_binding(self.b, name)?.ok_or_else(|| {
                LowerError::UnknownGlobal {
                    method: reference.to_string(),
                    name: name.clone(),
                }
            }),
            Literal::ClassVariable { class_name, name } => self
                .bindings
                .class_variable_binding(self.b, class_name, name)?
                .ok_or_else(|| LowerError::UnknownClassVariable {
                    method: reference.to_string(),
                    class: class_name.clone(),
                    name: name.clone(),
                }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capacities_leave_a_trailing_nil() {
        assert_eq!(table_capacity(0), 1);
        assert_eq!(table_capacity(1), 2);
        assert_eq!(table_capacity(3), 4);
        assert_eq!(table_capacity(4), 8);
        assert_eq!(table_capacity(1042), 2048);
        assert_eq!(SHARED, Tag(2));
        assert_eq!(CAPTURE_MANIFEST_SLOTS.len(), 6);
    }

    /// D175, D176: the mantissa's exact value, the greater of the two scales; no
    /// radix, no scale above 1000, and no exponent, which the lexer never puts with a scale.
    #[test]
    fn scaled_decimal_literals_read_exactly() {
        let read = |text: &str, scale: u32| {
            scaled_decimal_value(text, scale)
                .map(|(n, d, s)| (n.to_i64().unwrap(), d.to_i64().unwrap(), s))
        };
        assert_eq!(read("1.50s2", 2), Some((3, 2, 2)));
        assert_eq!(read("1.5s2", 2), Some((3, 2, 2)));
        assert_eq!(read("1s2", 2), Some((1, 1, 2)));
        assert_eq!(read("3s", 0), Some((3, 1, 0)));
        assert_eq!(read("1.5s", 1), Some((3, 2, 1)));
        assert_eq!(read("-3.25s2", 2), Some((-13, 4, 2)));
        assert_eq!(read("0s2", 2), Some((0, 1, 2)));
        assert_eq!(read("-0.00s2", 2), Some((0, 1, 2)));
        assert_eq!(read("1.234s2", 2), Some((617, 500, 3)), "the greater scale");
        assert_eq!(read("1.5s0", 0), Some((3, 2, 1)), "the greater scale");
        assert_eq!(
            read("3.14159s2", 2),
            Some((314159, 100000, 5)),
            "the greater scale"
        );
        assert_eq!(read("16r1Fs2", 2), None, "a radix");
        assert_eq!(read("2r1.1s2", 2), None, "a radix");
        assert_eq!(
            read("1s1000", 1000),
            Some((1, 1, 1000)),
            "the greatest scale"
        );
        assert_eq!(read("1s1001", 1001), None, "a scale beyond the bound");
        assert_eq!(
            read("1s4000000000", 4_000_000_000),
            None,
            "nothing is computed"
        );
        let digits = format!("0.{}1s", "0".repeat(999));
        let (n, _, s) = scaled_decimal_value(&digits, 1000).unwrap();
        assert_eq!(
            (n.to_i64(), s),
            (Some(1), 1000),
            "a thousand fraction digits"
        );
        let digits = format!("0.{}1s", "0".repeat(1000));
        assert!(
            scaled_decimal_value(&digits, 1001).is_none(),
            "fraction digits beyond the bound"
        );
        assert_eq!(
            read("1.5e2s2", 2),
            None,
            "not one literal: the Float 1.5e2, then s2"
        );
        let (n, d, s) = scaled_decimal_value("123456789012345678901234567890.5s1", 1).unwrap();
        assert_eq!(d.to_i64(), Some(2));
        assert!(n.to_i64().is_none() && s == 1, "a LargeInteger numerator");
    }

    #[test]
    fn errors_display() {
        let e: LowerError<String> = LowerError::PlanErrors(3);
        assert_eq!(e.to_string(), "the plan has 3 errors");
        let e: LowerError<String> = LowerError::Builder("boom".to_string());
        assert_eq!(e.to_string(), "boom");
        let e: LowerError<String> = LowerError::MissingClass {
            name: "Array".into(),
            needed_for: "tables".into(),
        };
        assert_eq!(
            e.to_string(),
            "the corpus defines no class Array, needed for tables"
        );
        let e: LowerError<String> = LowerError::UnsupportedLiteral {
            method: "A>>b".into(),
            literal: "16r1Fs2".into(),
        };
        assert_eq!(
            e.to_string(),
            "A>>b: the scaled decimal 16r1Fs2 is not decimal digits with a scale of at most 1000"
        );
        let e: LowerError<String> = LowerError::ScaledDecimalLayout {
            found: "fraction scale".into(),
        };
        assert_eq!(
            e.to_string(),
            "ScaledDecimal has the instance variables fraction scale; the runtime reads exactly \
             numerator denominator scale"
        );
        let e: LowerError<String> = LowerError::MissingSlot {
            class: "CaptureManifest".into(),
            slot: "mutableCells".into(),
        };
        assert_eq!(
            e.to_string(),
            "CaptureManifest has no instance variable mutableCells"
        );
        let e: LowerError<String> = LowerError::UnknownGlobal {
            method: "A>>b".into(),
            name: "Zork".into(),
        };
        assert_eq!(e.to_string(), "A>>b: the global Zork is not in the plan");
        let e: LowerError<String> = LowerError::UnknownClassVariable {
            method: "A>>b".into(),
            class: "A".into(),
            name: "V".into(),
        };
        assert_eq!(e.to_string(), "A>>b: A declares no class variable V");
        let e: LowerError<String> = LowerError::ValueGlobal {
            global: "G".into(),
            class: "Point".into(),
        };
        assert!(e.to_string().contains("value class Point"));
        let e: LowerError<String> = LowerError::IntegerLiteral {
            method: "A>>b".into(),
            text: "16rZZ".into(),
        };
        assert_eq!(e.to_string(), "A>>b: cannot read the integer literal 16rZZ");
        let stats = LowerStats {
            classes: 1,
            ..LowerStats::default()
        };
        assert!(
            stats
                .to_string()
                .starts_with(
                    "1 classes (0 value classes declared, 0 escape schemas, 0 export projections), 0 methods"
                )
        );
    }
}
