//! Corpus to image builder, verify and pack.
//!
//! Specification: ADR-005 (image format, verifier before installation, the lowering
//! decisions recorded in its implementation notes), ADR-004 (Tonel packages, declarations as
//! header data), ADR-001 and ADR-002 (header words, value completion, ownership tags),
//! §1.3 (completion), §1.7.1 (value declarations are validated as a whole), §19.11.1 (escape
//! schemas), decision D2 (the image is a build artefact of the sources).
//!
//! # Pipeline
//!
//! 1. [`plan_corpus`] reads the dependency-ordered [`mt_syntax::tonel::TonelPackage`]s of a
//!    corpus and [`BootPlan::build`] produces everything an image needs except the heap
//!    objects: the class hierarchy in superclass-first order with every class's instance
//!    layout and class-side layout (which begin with the runtime slots of a class object,
//!    [`CLASS_OBJECT_SLOT_NAMES`]), every method compiled with [`mt_compiler`] in the right
//!    class context, the symbol and global tables, the SHA-256 corpus hash, a
//!    [`BootSummary`] and the [`BootError`]s with file positions. Planning never stops at the
//!    first error.
//! 2. [`lower_plan`] lowers a plan without errors through an [`ImageBuilder`] — a trait of
//!    primitive heap operations whose [`HeapImageBuilder`] implementation owns an
//!    `mt_heap::Heap`, a root set of handles (collection may run inside any allocation) and
//!    a [`ValueCompleter`] that completes every value and declares every value class. The
//!    layouts are those of `mt_core::layout` and `mt_bytecode::layout`; everything they leave
//!    open is fixed and documented in [`lower`].
//! 3. [`build_image`] writes the result with [`image_meta`]: bytecode version, corpus hash,
//!    runtime layout version and the sources flag ([`image_flags`]). [`inspect`] reads images
//!    back for `manytalk inspect` and for tests.
//!
//! # Invariants
//!
//! - Every method in a plan has passed the bytecode verifier (the compiler runs it).
//! - A class appears in [`BootPlan::classes`] only if its whole superclass chain is defined
//!   and acyclic; its methods are compiled only then.
//! - The plan is deterministic: package order, then file order, then source order; the
//!   corpus hash depends on sources only, never on paths.
//! - A build is deterministic: the same plan and [`BootOptions`] (salt, ID key, sources
//!   flag) produce byte-identical images, because every allocation, every identity hash
//!   (seeded by the options) and every table order is fixed by the plan.
//! - The lowering driver never holds a raw oop; the heap builder re-reads the oop behind
//!   every handle at use time, so a collection inside any allocation is safe (tested with
//!   `gc_stress`).

pub mod bigint;
pub mod heap_builder;
pub mod image;
pub mod inspect;
pub mod lower;
pub mod plan;
pub mod sha256;
pub mod values;

pub use heap_builder::{
    BuildError, BuildReport, Handle, HeapBuildError, HeapImageBuilder, build_image,
    build_image_bytes,
};
pub use image::{
    ClassHandles, ClassSpec, CoreClasses, ImageBuilder, WellKnownObjects, heap_format, image_flags,
    image_meta, meta_is_compatible,
};
pub use inspect::{ImageHeader, ImageReport, ImageView, InspectError, inspect_image, read_header};
pub use lower::{LowerError, LowerStats, lower_plan};
pub use plan::{
    BootError, BootErrorKind, BootOptions, BootPlan, BootSummary, CLASS_OBJECT_SLOT_NAMES,
    ClassLayout, PlannedClass, PlannedMethod, plan_corpus,
};
pub use values::{CompleterError, TestCompleter, ValueClassDecl, ValueCompleter};
