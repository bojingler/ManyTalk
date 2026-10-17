# Changelog

All notable changes to ManyTalk are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow semantic versioning
once 0.1.0 is cut at milestone M7.

## [Unreleased]

### Added

- Repository foundation (milestone M0): git repository, `.gitignore` excluding Claude Code
  artifacts, specification documents under `spec/`, documentation set (`README`, `LICENSE`
  placeholder, `CONTRIBUTING`, `SECURITY`, `docs/`), architecture decision records ADR-001 to
  ADR-008, Cargo workspace skeleton (17 crates, Rust 1.99, edition 2024), `manytalk` CLI
  skeleton, `tools/spec_matrix.py` generating `conformance/matrix.toml` and `docs/coverage.md`
  from the specification (249 requirements, each assigned to a spec stage), `scripts/check.sh`
  gates.
- `mt-syntax`: zero-copy lexer, recursive-descent parser and AST for Smalltalk-80 methods and
  doits with spans and positioned errors, plus a Squeak/Pharo chunk-format reader; parses all
  138,076 methods of the local Pharo 12 sources with zero false rejections in 0.28 s (M0 exit
  criterion).
- Pre-M1 spikes under `spikes/` (standalone Cargo workspaces, results in each `RESULTS.md`):
  `toy-heap` (hash/ID invariants across moving GC and image round-trip; lazy side-table IDs
  confirmed), `flat-loop` (native continuation frames; ≈ 235 M steps/s), `versioned-cell`
  (ordinary shared writes must not tick the global clock; strong isolation and SC litmus pass),
  `authority-barrier` (per-operation tag-set cache adopted; 2.2–2.4 % overhead in dispatch-bound
  code). Evidence recorded in ADR-001, ADR-002, ADR-003 and ADR-006.

- MIT license (`LICENSE`, `license = "MIT"` in the workspace manifests).
- Conformance tooling (work stream D, M1): `tools/matrixlib.py` shared row model and renderers;
  `tools/conformance_sync.py` links `<conforms: 'ID'>` pragmas in the corpus to matrix rows
  (`--sync`, `--check`, `--report`); `tools/conformance_results.py` ingests the results schema
  (version 1) written by `manytalk test --coverage` and gates a milestone with `--stage N`; 50
  tool tests run from `scripts/check.sh`. `mt-conformance` scaffold: `InjectionPoint` for the
  seven §27.6.10 rows, `Governor`/`CountingGovernor` fault injection, `Xorshift64Star`,
  `ScheduleScript` with cycle-rejecting validation (32 tests).

### Specification

- 2026-10-17: `foundation_specification.md`, `companion.md` and `mission_statement.md` moved
  unchanged into `spec/`.
