# Architecture decision records

One record per load-bearing decision. Statuses: **Proposed** (under discussion, defaults apply),
**Accepted** (binding; code follows it), **Accepted in part** (the named sections bind, the rest
stays Proposed), **Superseded by ADR-nnn**. Each record has Context,
Decision, Consequences and, where a spike produced numbers, Evidence.

| ADR | Title | Status |
|---|---|---|
| [ADR-001](ADR-001-object-header-ids-hashes.md) | Object header, formats, object IDs and identity hashes | Accepted (2026-10-18) |
| [ADR-002](ADR-002-ownership-and-access-barrier.md) | Ownership representation and the access barrier | Accepted (2026-10-18) |
| [ADR-003](ADR-003-process-scheduler-ledger.md) | Logical process, continuation, scheduler and admission ledger | Accepted (2026-10-18) |
| [ADR-004](ADR-004-syntax-sources-declarations.md) | Syntax policy, Tonel sources, declarative forms, literals | Accepted (2026-10-18) |
| [ADR-005](ADR-005-bytecode-and-image-format.md) | Bytecode set and image format | Accepted (2026-10-18); runtime layout version 9 since slice WS-A11.3 (2026-10-27, ADR-021 E.4 b: the ASCII kind among the format kinds), 8 since slice M7.0 (2026-10-23, ADR-021 F.1: the declarations record's `{ name. form }` pairs) |
| [ADR-006](ADR-006-transactions-and-level0-hooks.md) | Transaction design and day-one hooks for transactions and Level 0 | Accepted (2026-10-28, D39): the instrumentation rule and the day-one hooks since 2026-10-18, the transaction design as ADR-019 (2026-10-21) and ADR-020 (2026-10-23) built it; Level 0 staging Proposed until M8 |
| [ADR-007](ADR-007-rust-dependency-policy.md) | Rust dependency policy | Accepted (2026-10-18) |
| [ADR-008](ADR-008-web-protocol-and-security.md) | Web protocol and security model | Accepted (2026-10-18) |
| [ADR-009](ADR-009-bootstrap-phases-and-native-corpus.md) | Bootstrap in phases (lowering, in-image boot, self-hosting) and a ManyTalk-native corpus | Accepted (2026-10-17) |
| [ADR-010](ADR-010-iterable-contract-two-roots.md) | Iterable, the common contract of collections and streams, with two roots | Accepted (2026-10-17) |
| [ADR-011](ADR-011-m2-runtime-interfaces.md) | M2 runtime interfaces — reference executor, wait protocol, facilities, shared storage, boundary validation, failure publication, ledger | Accepted (2026-10-18); the amendment "observing a cancelled producer" (slice A11) accepted as built on 2026-10-19 |
| [ADR-012](ADR-012-immutable-temporaries-by-default.md) | Immutable temporaries by default (`\| x \|` assign-once, `\| x := expr \|`, `\| var y \|` cells), the package policy for classic code, conversion on import | Accepted (2026-10-17) |
| [ADR-013](ADR-013-one-plan-per-operation-under.md) | One capture-and-authority plan per operation, passed with `under:` (`CapturePlan` value composed with `,` or built with a cascade) | Accepted (2026-10-17); amendment "boundary-capture warnings" (slice A13) accepted as built on 2026-10-20 |
| [ADR-014](ADR-014-sealed-class-side-state-and-system-services.md) | Sealed class-side state (constants after boot, `var` for mutable class variables, rebinding only through code modification) and system services (actors from M3) | Accepted (2026-10-17); amendment "forms of class-side bindings" (D19) accepted as built on 2026-10-28 (D39): local, dynamic and once with WriteOnce and SharedCache (ADR-021 F.1, F.2; WS-B7.1, WS-C8.1, WS-B6.3, WS-A11.1) |
| [ADR-015](ADR-015-memory-model-race-freedom-through-ownership.md) | Memory model: data-race freedom through ownership (plain access for owned and immutable data, sequentially consistent access only for shared cells, synchronizing hand-overs) | Accepted (2026-10-17) |
| [ADR-016](ADR-016-failure-export-projections-and-describers.md) | Failure export beyond the fixed vocabulary: reference-free values crossing without a walk, declarative export projections, optional contained describers outside the baseline | Accepted (2026-10-18) |
| [ADR-017](ADR-017-m3-actors-runtime-interfaces.md) | M3 runtime interfaces — actors: identity and regions, acceptance, turns, mailboxes, requests, lifecycle, wait-chain diagnostics, system services | Accepted (2026-10-18); amendment "default-bounded mailboxes" (slice A14) accepted as built on 2026-10-20 |
| [ADR-018](ADR-018-m4-structured-execution-runtime-interfaces.md) | M4 runtime interfaces — structured execution: grants and borrows, allocation leases, compound acceptance, task scopes, parallel collections and reductions, cheaper children | Accepted (2026-10-19), with its amendments "default allocation leases and redelegation without a depth" (slice A9), "scoped results observed per fork" (slice A10, E.7) and "no parallel sequential fold" (slice A12, F.1, F.6), each accepted as built on 2026-10-19 |
| [ADR-019](ADR-019-m5-transactions-runtime-interfaces.md) | M5 runtime interfaces — transactions: attempts and rollback coverage, the shared-memory protocol, failure export, suspended and waiting access, shared regions of ordinary objects | Accepted (2026-10-21) as built, with the departures in its implementation notes and the amendments made at the merges (D34); written in M5's design round (2026-10-20), revised the same day after an independent review, its nine questions decided the same day, the ninth through a revision of the Foundation's §18.1 |
| [ADR-020](ADR-020-m6-closed-child-transactions-runtime-interfaces.md) | M6 runtime interfaces — closed child transactions: child attempts and families, ordered establishment and witnesses, recovery, failure across child boundaries, `atomicNested:`, transaction-compatible structured operations, transaction-local grants for families | Accepted (2026-10-23) as built, with the departures in its implementation notes and the amendments made at the merges (D36); written in M6's design round (2026-10-21), revised twice after an independent review, its ten questions decided by the owner (D35, 2026-10-21) — question 7's scaling target set on 2026-10-23 —; completes ADR-006's "Closed children (§20)"; slice M6.0 built its vocabulary (2026-10-22), with the amendments of ADR-002, -003, -006, -008, -011, -013, -015, -016, -018 and -019 and a note in ADR-017; built in three rounds and closed with M6 on 2026-10-23 |
| [ADR-021](ADR-021-m7-first-outcome.md) | M7 — the first outcome, ManyTalk 0.1 for macOS: the staged-conformance statement, the in-image compiler at the bootstrap fixpoint, the code-modification path and the editing web tools, the §34.4 baseline, the class-side forms, packaging and the release | Accepted (2026-10-28) as built, with the departures in its implementation notes and the amendments made at the merges (D39); written in M7's design round (2026-10-23), its sixteen questions decided the same day (D37), the outcome of the owner's §34.4 target by D38 (2026-10-27); built in three rounds and closed with M7 on 2026-10-28; settles every hand-over of ADR-001 to ADR-020 and the roadmap to M7 (its section L); slice M7.0 built its vocabulary (2026-10-23: version 0.1.0, runtime layout version 8, `compilerCompile`, the placeholders, `SystemChange`'s kinds, `ToolSession`'s operation names), with the amendments of ADR-001, -002, -004, -005, -008, -009, -011, -012, -013, -014, -015, -016, -017, -018, -019 and -020 and a note in ADR-006 |
| [ADR-022](ADR-022-m8-restricted-level0-runtime-interfaces.md) | M8 runtime interfaces — restricted Level 0 (stage 7) as a flagged experiment: the `--level0` session switch and the statement's change, the checked effect summary (runtime guards, a static candidacy summary), the speculative attempt on a helper worker, deferred references on the issuing frame's stack, the barriers, the differential oracle against the reference executor, the §34.4 measurement and the go/no-go rule, M7's hand-overs scheduled | Proposed (2026-10-28; revised 2026-10-29 after the independent review, its eight findings accepted): written in M8's design round; its twelve questions decided by the owner on 2026-10-29 (D40), every one as proposed; completes ADR-006's "Level 0 staging"; slice M8.0 built its vocabulary (2026-10-29: `--level0` parsed and read, the skeleton `Level0` and `Speculative` modes, the attempt table and the helper entry called by nothing, the deferred oop's encoding, the candidacy summary, the diagnostics `levelZeroMode` and `levelZero`, the stage-7 vocabulary), with the amendments of ADR-001, -002, -003, -005, -006, -008, -009, -011, -013, -014, -015, -016, -017, -018, -019, -020 and -021 |
| [ADR-023](ADR-023-weak-references.md) | Weak references in two steps — W1, the corpus concept with its contract final while every entry is still held strongly (`WeakArray`, `WeakIdentitySet`, `Ephemeron`, `WeakIdentityKeyDictionary`); W2, the runtime that makes it weak: the collector's weak policy at runtime layout 10 (values, shared storage, lent regions and owners inside a transaction held strongly in M8), ephemerons as a heap format with an indexed fixpoint, the weak symbol table, the reclamation of unreachable idle actors — and the corpus's adoption now | Proposed (2026-10-29): written in a design round during M8's round 1 after the owner's decision D44, revised the same day after its independent review; its eleven questions the owner's, defaults applying until decided |

Template:

```markdown
# ADR-nnn: Title

Status: Proposed | Accepted | Superseded by ADR-mmm
Date: YYYY-MM-DD
Spec: §…

## Context
## Decision
## Consequences
## Evidence (optional)
## Open questions (optional)
```
