# ADR-007: Rust dependency policy

Status: Accepted (owner approval 2026-10-18 after the acceptance review: "ADR-001 to 005, 007, 008 and 011 accepted; ADR-006 accepted in part (instrumentation rule and day-one hooks), its transaction design stays Proposed until M5; open questions as recommended")
Date: 2026-10-17

## Context

The VM is a long-lived runtime whose correctness is argued from a specification. Third-party
crates add supply-chain surface, compile time and semantics we do not control. Some tooling
(property testing, model checking, benchmarking) is nevertheless far better than anything we
would write ourselves.

## Decision

- **Toolchain**: stable channel pinned by `rust-toolchain.toml`; edition 2024; the workspace
  `rust-version` is the stable release current at project start (1.99) and is raised
  deliberately, never implicitly.
- **Runtime crates** (`mt-core`, `mt-heap`, `mt-values`, `mt-ledger`, `mt-authority`,
  `mt-process`, `mt-sched`, `mt-bytecode`, `mt-interp`, `mt-facilities`, `mt-tx`): **std only**
  as normal dependencies. Work-stealing deques, atomics, hashing and the like are written in the
  repository with tests.
- **Tooling crates** (`mt-syntax`, `mt-compiler`, `mt-net`, `mt-boot`, `manytalk`): std by
  default; a third-party crate may be added by amending this ADR with the crate, version, reason
  and the alternative rejected. Candidates already anticipated: none for M0–M1 (the CLI parses
  its own arguments; the web server is written in ManyTalk over `mt-net`'s byte primitives).
- **Dev-dependencies** (tests, benches): allowed without amendment from this list —
  `proptest` (property tests), `loom` (concurrency model checking), `criterion` (benchmarks),
  `stateright` (model checking of protocols). Anything else requires an amendment.
- **`unsafe`**: denied workspace-wide by lint; `mt-core` and `mt-heap` opt in at crate level,
  and every `unsafe` block carries a `// SAFETY:` comment. Other crates may not use `unsafe`.
  *Note 2026-10-17 (ADR-011 A.2):* no change in M2 — `mt-sched`'s work deque is a
  `Mutex<VecDeque<Pid>>` behind `push/pop/steal`; a Chase–Lev deque, if the 16-core soak shows
  the lock, needs an amendment of this record for the one `unsafe` module `mt-sched::deque`.*
  *Note 2026-10-17 (ADR-011 A.2, slice 2):* the shared heap keeps every new `unsafe` inside
  `mt-heap`, each block with its `// SAFETY:` comment:
  - the construction of `Box<[AtomicU64]>` from a zeroed `Box<[u64]>` (`space`; identical layout,
    one allocation, reconstructed once);
  - the atomic class table built the same way over five-word slots (`classes`);
  - the lent roots of the safepoint handshake (`handshake::Lent`): a raw `*mut dyn Roots` that
    a parked worker publishes and keeps valid by staying inside the lending call until the round
    is released.
  No other crate uses `unsafe`; the work deque is still a mutex.*
- **Auditing**: `cargo tree` is reviewed when a dependency changes; a `cargo deny` configuration
  is added once the first third-party normal dependency lands.

## Consequences

- Early milestones write a few things by hand (argument parsing, a Chase–Lev deque, SHA-1 for
  the WebSocket handshake lives in the corpus) in exchange for a fully auditable runtime.
- Dependency decisions are visible in version control as ADR amendments.
