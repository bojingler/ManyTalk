# TESSERA roadmap

Where TESSERA on ManyTalk is going. The sections below are:
- the milestones, each with what it brings, its gate and its status;
- what was moved between milestones, by name;
- the hood items still to build;
- the pages and the plugin, milestone by milestone.

This page looks forward; what is done is in [CHANGELOG.md](CHANGELOG.md). The reasons and the
decisions (T1 onward) are in [ADR-T01](../docs/adr/ADR-T01-tessera-remote-objects.md). The
specification is
[`spec/TESSERA_foundation_specification.md`](../spec/TESSERA_foundation_specification.md). Its
Phases 1 to 3 (an authority home, moves, distributed GC, retained history, forks) and its
Appendix B are beyond this plan's horizon.

## Where it stands (2026-12-02)

- TM0, TM1 and TM2 are complete.
- TM3 is under way: a node runs as a process of its own over its files. Across three node
  processes a request runs once although its leader is killed after the commit, and the killed
  node comes back over its files (the gate's first run, 2026-12-01), and the checker written
  apart accepts the run's history. The plugin teaches testing and running nodes, and its
  examples are checked in the project's image.
- Nothing of TESSERA is on `main` yet. Every change in main's areas stays on `TESSERA` until the
  merge (T4, T29), and the merge is the final outcome (T5).
- The branch is pushed from TM3 on, after a full `scripts/check.sh` on the exact tree (T21, T33).

| Milestone | What it brings | Gate | Status |
|---|---|---|---|
| TM0 | The design record and spikes in a running image | ADR-T01 accepted | done 2026-11-24 |
| TM1 | One home in one image: the object model and the request contract (§1) | Edition 16's vectors and §7.2's one-home cases, both executors | done 2026-11-27 |
| TM2 | Three replicas, simulated in one image | §8's decisive test, the election cases, §2.2's crash case | done 2026-12-01 |
| TM3 | Three processes on one machine | §8's decisive test across processes | under way |
| TM4 | Phase 0a complete | §7.2 and §7.3 for 0a | next |
| TM5 | Phase 0b: several homes | the staging model of §7.8 | |
| TM6 | Phase 0c | the outbox lifecycle against the test journal and recipient | |
| TM7 | The security layer (§6.5) | the `TS` vectors, the two-peer run of §7.10 | |
| TM8 | The merge with `main` | one full check on the exact tree; the hood as separate commits | the administrator's call |

## TM3: three processes on one machine

- **Done:** two processes exchange a request (`Tessera-Net`,
  `crates/manytalk/tests/tessera_nodes.rs`), over `netConnect` (H4) and `run`'s options for nodes
  (H12); a process connects only to its own listeners and to ports named at start
  (`run --connect <port>`, T32).
- **Done: a data directory** (H5): `run --data-dir <dir>` grants one directory per process, with
  append-and-sync, ranged read, size, listing, delete, atomic replace and truncate
  (`SystemData`); `test` grants each run a scratch one.
- **Done: a voter's state in files** (`Tessera-Store`, tested over a disk in memory and over
  real files): `TesseraFileStore`, the log as segments of checksummed records, the term and
  vote in two copies replaced atomically, a torn tail cut on open and any other damage stopping
  the voter (§2.1, §7.3). Full checkpoints wait for TM4's compaction: until then a node recovers
  by replaying its log.
- **Done: the node** (`Tessera-Node`): one loop per process owns the voter over its file
  store, Raft's connections and the deadlines on the monotonic clock; the home reaches it
  through its log port. `TesseraNodeMain` starts a node; peers sit on fixed ports, which the
  harness chooses and grants with `--connect`. Three loops in one image elect, commit and apply.
- **Done: the harness**: three node processes and a caller; the leader is killed after its
  commit, the caller's retry under the same key is answered from the record, and the killed node
  restarts over its files (`crates/manytalk/tests/tessera_nodes.rs`).
- **Done: the skills** `testing` and `operating` with the pages they follow, and the plugin's
  check, which evaluates the skills' marked examples in the project's image
  (`tessera/tools/plugin_check.py`, in `scripts/check.sh`).
- **Done: the histories of processes**: the gate's caller keeps its deliveries and replies, and
  a node gives the group's committed log; the checker written apart accepts the run's history
  (T27).
- **Still to come:** more of §8's faults across processes (a lost reply, a crash during
  application).

## TM4: Phase 0a complete

- **Lifetimes:**
  - retirement and the ledger of elapsed time;
  - session lifetime;
  - closure and compaction to markers with dispositions;
  - qualifying checkpoints.
- **Bounds:**
  - budgets and quotas;
  - the outbox quota;
  - the profile's bounds, with the work budget H3;
  - `maxBatch` as a parameter.
- **Fencing mechanism 3** (T26): leases on stub statements, with the cases moved here by name.
  These are §7.2's allocation cases with the identity authority unavailable (L2381,
  L2417–L2421), which need leases that outlast its outage, and the authority's further ranges.
- **The port's profile MT-P0-1 published:** every difference from TESSERA as written, with its
  bounds.

## TM5: Phase 0b, several homes

- Declared dependencies (`reading:` and `testing:`).
- Staging by closure bundle, with the supplier's statements verified through the trust seam.
- Staging places, the deadline, observations of publication, and early shedding.
- §7.2's staging cases, among them those moved here by name:
  - `UndeclaredRead` from a deposed leader;
  - a leader replaced between an attempt's staging and its evaluation.

## TM6: Phase 0c

- Certified coverage, retired ranges, horizons and pins.
- The outbox lifecycle against the test journal and the test recipient.

## TM7: the security layer

The trust suite `TS-1` (H8) replaces the open stub suite behind the seam that exists since TM1.
It brings:
- secure channels, credentials and the floor;
- enrollment, renewal and key rotation;
- signed statements;
- the `TS` vectors and §7.10's two-peer run.

Then machines beyond one, with addresses beyond loopback.

## TM8: the merge with `main`

Main is merged in, and one full check passes on the exact tree. The branch also delivers:
- the hood as separate commits, each with its ADR amendment;
- ADR-T01 and the decisions T1 onward, listed for their ADR and D numbers;
- the extension's tests in `scripts/check.sh` under both executors;
- the hood's entries from [CHANGELOG.md](CHANGELOG.md), copied into ManyTalk's changelog;
- the `tessera` plugin beside `manytalk`.

Main and the administrator own the README's status, ManyTalk's roadmap and the conformance
statement. TESSERA is maintained on `main` afterwards.

## Hood items still to build

Built so far: H1, H2, H4, H5, H6, H9, H10, H11 and H12 (see [CHANGELOG.md](CHANGELOG.md)).

| Item | What | When |
|---|---|---|
| H3 | A work budget on a turn's attempt that no handler inside can swallow | TM4 |
| H7 | Waiting on many long-lived peer links without one pool thread each | TM3 or later, on evidence |
| H8 | The trust suite `TS-1` and addresses beyond loopback | TM7 |
| optional | Identity by OID inside `==`; a strict gate on diagnostics in a turn; a reply hook converting residents | on evidence |

## Pages and plugin for application developers

The branch's decisions T34 to T36: the pages in [docs/](docs/), and the Claude Code plugin in
[claude-code/](claude-code/README.md). Both are kept true in the same commit as the code they
describe.

| When | Pages | Plugin |
|---|---|---|
| done | [guide.md](docs/guide.md), [answers.md](docs/answers.md) | the skill `requests`; the case `rule-retry-under-the-same-key` |
| TM3, done | [testing.md](docs/testing.md), [deploying.md](docs/deploying.md) | the skills `testing` and `operating`; the check `tessera/tools/plugin_check.py`, which runs the skills' examples in the project's image |
| TM4 | `modelling.md`, `profile.md` | the skill `modelling` |
| TM5, TM7 | updated for staging and for the security layer | updated |
| TM8 | — | the plugin beside `manytalk`; `manytalk`'s language and concurrency skills told of the third root and the turn |

## Open questions on the specification's text

These findings against TESSERA's text are collected for the administrator and not acted on. They
are named in ADR-T01's notes of TM2:
- §2.1 L910–911: a rebuilt voter's vote;
- Appendix A's coalescing row bounds waiting attempts per key, where §6.2 bounds each group;
- §6.2 sheds past the group bound with `QueueFull`, which L1094 lets conform only while the queue
  is full.
