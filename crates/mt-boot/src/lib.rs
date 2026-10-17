//! Corpus to image builder, verify and pack.
//!
//! Specification: ADR-005 (image format, verifier before installation), ADR-004 (Tonel
//! packages, declarations as header data), §1.7.1 (value declarations are validated as a
//! whole), §19.11.1 (escape schemas), decision D2 (the image is a build artefact of the
//! sources).
//!
//! # This slice (M1b, heap-independent)
//!
//! [`BootPlan::build`] takes the dependency-ordered [`mt_syntax::tonel::TonelPackage`]s of
//! a corpus and produces everything an image needs except the heap objects:
//!
//! - the class hierarchy in superclass-first order, with every class's instance layout
//!   (slots along the whole superclass chain, value fields for value classes) and metaclass
//!   layout (the instance layout of `Class` when the corpus defines it, then the class-
//!   instance variables of the chain), its class variables with their declaring class, its
//!   kind, shape, descriptor data and escape schema;
//! - every method compiled with [`mt_compiler`] in the right [`mt_compiler::ClassContext`]
//!   against a global scope made of all class names, the packages' `#globals` and
//!   [`BootOptions::extra_globals`], with primitive effects from
//!   [`BootOptions::primitive_effects`];
//! - the symbol and global tables, the globals to instantiate, the SHA-256 corpus hash for
//!   `manytalk verify`, a [`BootSummary`] and a list of [`BootError`]s with file positions
//!   (hierarchy problems, duplicates, compile errors). Planning never stops at the first
//!   error.
//!
//! [`ImageBuilder`] is the boundary where `mt-heap` plugs in; lowering a plan through it is
//! the next slice and is described in [`image`], together with the facts of `mt-heap` that
//! shape the boundary (handles instead of oops, `nil` first, formats, class records, the
//! special-objects image root, `ImageMeta`).
//!
//! # Invariants
//!
//! - Every method in a plan has passed the bytecode verifier (the compiler runs it).
//! - A class appears in [`BootPlan::classes`] only if its whole superclass chain is defined
//!   and acyclic; its methods are compiled only then.
//! - The plan is deterministic: package order, then file order, then source order; the
//!   corpus hash depends on sources only, never on paths.

pub mod image;
pub mod plan;
pub mod sha256;

pub use image::{
    ClassHandles, ImageBuilder, SpecialObject, WellKnownObjects, heap_format, image_meta,
};
pub use plan::{
    BootError, BootErrorKind, BootOptions, BootPlan, BootSummary, ClassLayout, PlannedClass,
    PlannedMethod, plan_corpus,
};
