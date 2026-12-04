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

## Where it stands (2026-12-04)

- TM0 to TM4 are complete. TM4 claims Phase 0a under the port's profile MT-P0-1
  ([docs/profile.md](docs/profile.md)), with the two differences it states (T38): the ledger of
  elapsed time, full checkpoints and compaction, retirement, session lifetime and compaction, the
  bounds with the turn's work bound, and fencing mechanism 3 with the identity authority as a
  process of its own. Its conformance report ([docs/conformance-0a.md](docs/conformance-0a.md))
  says what was tested; the checker written apart accepts the history of every simulated group
  case and of both gate runs across processes. The pages and the plugin teach modelling, requests,
  testing and running nodes, and the plugin's examples are checked in the project's image.
- Next is TM5, Phase 0b: several homes, declared dependencies and staging.
- Nothing of TESSERA is on `main` yet. Every change in main's areas stays on `TESSERA` until the
  merge (T4, T29), and the merge is the final outcome (T5).
- The branch is pushed from TM3 on, after a full `scripts/check.sh` on the exact tree (T21, T33).

| Milestone | What it brings | Gate | Status |
|---|---|---|---|
| TM0 | The design record and spikes in a running image | ADR-T01 accepted | done 2026-11-24 |
| TM1 | One home in one image: the object model and the request contract (§1) | Edition 16's vectors and §7.2's one-home cases, both executors | done 2026-11-27 |
| TM2 | Three replicas, simulated in one image | §8's decisive test, the election cases, §2.2's crash case | done 2026-12-01 |
| TM3 | Three processes on one machine | §8's decisive test across processes | done 2026-12-02 |
| TM4 | Phase 0a complete | §7.2 and §7.3 for 0a | done 2026-12-04 |
| TM5 | Phase 0b: several homes | the staging model of §7.8 | |
| TM6 | Phase 0c | the outbox lifecycle against the test journal and recipient | |
| TM7 | The security layer (§6.5) | the `TS` vectors, the two-peer run of §7.10 | |
| TM8 | The merge with `main` | one full check on the exact tree; the hood as separate commits | the administrator's call |

## Left open by TM3 and TM4

- **Proposed from TM3**, for the administrator's decision:
  - `run --data-dir` takes an exclusive lock on the directory, so that two processes never run
    one voter's state (§2.1);
  - the data directory's files are opened without following a symbolic link, closing the gap
    between the look and the open (H5), which needs `openat` and `O_NOFOLLOW` beyond std and
    so an exception to ADR-007's rules.
- **A session's close across processes**: the close and the identity authority's certification
  of a closed session are carried in one image and on a simulated group, not yet between
  processes (the profile's difference 21).
- **A simulated case that stops its world**: `TesseraGroupCase`'s `tearDown` stops none of the
  world's actors, harmless under the test runner (a process a test) but not for many cases in
  one process.
- **What the checker does not judge yet** ([docs/checker.md](docs/checker.md)): the disposition
  period, a close's evidence beyond the session's record, the inclusion lag itself (no wall time
  in a history), and the details `shop-1` leaves open.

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

Built so far: H1, H2, H3, H4, H5, H6, H9, H10, H11, H12 and H13 (see [CHANGELOG.md](CHANGELOG.md)).

| Item | What | When |
|---|---|---|
| H7 | Waiting on many long-lived peer links without one pool thread each | on evidence |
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
| TM4, done | [profile.md](docs/profile.md), [edition.md](docs/edition.md), [modelling.md](docs/modelling.md), [conformance-0a.md](docs/conformance-0a.md) | the skill `modelling` |
| TM5, TM7 | updated for staging and for the security layer | updated |
| TM8 | — | the plugin beside `manytalk`; `manytalk`'s language and concurrency skills told of the third root and the turn |

## Open questions on the specification's text

These findings against TESSERA's text are collected for the administrator and not acted on. They
are named in ADR-T01's notes of TM2:
- §2.1 L910–911: a rebuilt voter's vote;
- Appendix A's coalescing row bounds waiting attempts per key, where §6.2 bounds each group;
- §6.2 sheds past the group bound with `QueueFull`, which L1094 lets conform only while the queue
  is full.

Answered: §2.4 L1041's "reads", raised in TM4. The administrator answered on 2026-12-04 (ADR-T01's
notes of TM4): a retry lookup is a logged read, but §1.4 rule 5 makes it `OutcomeUnknown`, as the
home answers. The revised text, which also names a strict read's response and a refused write's
reason, is the administrator's; the port takes its names when it comes.
