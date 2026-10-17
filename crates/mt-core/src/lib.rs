//! Oop tagging, object header layout, object IDs and error categories; no logic.
//!
//! Specification: §1–2, §4.11.4; ADR-001.
//!
//! Milestone M0 skeleton: this crate fixes its place in the dependency graph; its
//! contents arrive with the milestones listed in `docs/roadmap.md`.

// This crate owns raw heap access. Every `unsafe` block carries a `// SAFETY:` comment (ADR-007).
#![allow(unsafe_code)]
