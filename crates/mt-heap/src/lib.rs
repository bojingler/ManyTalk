//! TLABs and per-attempt chunks, object formats, stop-the-world moving GC, safepoint handshake primitive, IdTable, image save/restore.
//!
//! Specification: §2, §29; ADR-001, ADR-005.
//!
//! Milestone M0 skeleton: this crate fixes its place in the dependency graph; its
//! contents arrive with the milestones listed in `docs/roadmap.md`.

// This crate owns raw heap access. Every `unsafe` block carries a `// SAFETY:` comment (ADR-007).
#![allow(unsafe_code)]
