# Contributing to ManyTalk

## The specification is the contract

`spec/foundation_specification.md` and `spec/companion.md` define the language. Code implements
them; it does not reinterpret them. When the implementation and the specification disagree, the
disagreement is raised explicitly: either the code changes, or a specification revision is
proposed, recorded in `CHANGELOG.md` under "Specification" and in an ADR.

Every normative requirement has a stable identifier in `conformance/matrix.toml`
(see [docs/conformance.md](docs/conformance.md)). A change that implements a requirement adds or
updates the test that carries its `<conforms: 'ID'>` pragma and flips the matrix row.

## How work is organised

- **Milestones** follow the specification's own implementation sequence (§34). Scope and exit
  criteria live in [docs/roadmap.md](docs/roadmap.md).
- **Work streams** own crates and corpus packages; see
  [docs/development.md](docs/development.md). Cross-stream interfaces are fixed by ADRs first.
- **Architecture decision records** in `docs/adr/` record every load-bearing decision with
  status Proposed, Accepted or Superseded. Changing a layout described in
  [docs/architecture.md](docs/architecture.md) requires a new or amended ADR.
- **Documentation is part of done.** A change that adds behaviour updates the relevant
  documents in the same change: `README.md` status, `CHANGELOG.md`, `docs/roadmap.md`,
  `docs/architecture.md`, rustdoc, corpus class comments. Generated documents
  (`docs/coverage.md`) are never hand-edited.

## Gates

`scripts/check.sh` must pass before a change is considered complete:

- `cargo fmt --all --check`
- `cargo build --workspace`
- `cargo test --workspace`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo doc --workspace --no-deps` with `RUSTDOCFLAGS="-D warnings"`
- `manytalk lint corpus` (no capture-plan findings and no boundary captures: a block literal sent
  to a boundary operation that captures a `var` cell no plan snapshots or a process-owned `self`;
  a test of the rejection itself declares `<expectsBoundaryRejection>`)
- `tools/spec_matrix.py --check` (no orphaned or missing conformance IDs)
- `python3 -B -m unittest discover -s tools/tests` (the Python tools' tests)

## Conventions

- Rust edition 2024; `unsafe` only in `mt-core`, `mt-heap` and header access, each block with a
  `// SAFETY:` comment.
- Every crate has a `//!` crate-level comment naming the specification sections it implements
  and the invariants it maintains.
- Every corpus class has a class comment; every package a package comment. Kernel code is
  Level 0-friendly and uses ManyTalk's facilities (ADR-009 Decision 3); a compatibility question
  becomes a row in `docs/compatibility-plan.md`, not a kernel feature. Corpus code follows the
  language conventions of `docs/development.md`: immutable temporaries with `var` for cells
  (ADR-012), one `under:` plan per operation (ADR-013), sealed class-side state and system
  services (ADR-014).
- A class is a subclass of `IdentityObject` or `ValueObject`, never of `Object` (Foundation §1:
  the two roots; ADR-021 F.7). A class with mutable state, or a class-side-only class whose
  protocol is external effects or mutation of its arguments, is an identity class; a class whose
  instances are immutable and compared by content is a value class (`#kind : #value` with
  `#fields`, factories over `basicNew` and `complete`, no `=`, `hash` or `new` of its own); a
  class-side-only helper with a pure protocol is an abstract value class (`#superclass :
  #ValueObject, #kind : #abstract`). Row `R-1-01` (`Conformance-Execution.ObjectBranchesTest`)
  asserts in the image that `Object subclasses` is exactly the two roots and that a class defined
  at run time under `Object` is refused before effect.
- Commit messages: imperative subject line, body explaining the why, references to spec sections
  (`§4.16.3`) and conformance IDs (`F-34.3-017`) where relevant.