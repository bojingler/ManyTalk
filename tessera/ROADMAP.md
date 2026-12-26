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

## Where it stands (2026-12-18)

- TM0 to TM4 are complete. TM4 claims Phase 0a under the port's profile MT-P0-1
  ([docs/profile.md](docs/profile.md)), with the two differences it states (T38): the ledger of
  elapsed time, full checkpoints and compaction, retirement, session lifetime and compaction, the
  bounds with the turn's work bound, and fencing mechanism 3 with the identity authority as a
  process of its own. Its conformance report ([docs/conformance-0a.md](docs/conformance-0a.md))
  says what was tested; the checker written apart accepts the history of every simulated group
  case and of both gate runs across processes. The pages and the plugin teach modelling, requests,
  testing and running nodes, and the plugin's examples are checked in the project's image.
- TM5 is complete (2026-12-04 to 05): Phase 0b's staging, with several homes in a group and
  several groups in the simulated world (T49 to T52). Built: several homes in one group with the
  history format's version 3 and its checker (slice 5a), declarations in requests and the supplier
  of closure bundles (slices 5b1, 5b2), staging at the leader with its staged-byte bound, places
  and deadline (5b3), the turn's reads of what was staged, with `UndeclaredRead` and
  `CrossHomeTransaction` (5b4), several groups in the simulated world (5c), time in staging:
  slow and silent suppliers and the holds of staging places, measured (5d1), probes with early
  shedding (5d2), the observation of publication at the object's home (5e1), and attempts that
  await an observation with the decision `NotYetPublished` or `ObjectGone` (5e2), and the fetch
  that a lagging supplier declines made again of another supplier (5e2b), and an attempt that
  awaits publication at its position past its deadline, giving way on a full queue and ended by
  its session's closure (5e3), and lookups at the identity authority of OIDs that no home holds,
  decided `NotYetPublished` at the turn's own home (5e4a), and a rise of the floor during a wait
  or before an evaluation, with the records of answers in the report (5e4b), and observations
  under a full queue, with the ledger's ticks while an entry waits and retirements counted among
  the entries (5e5a), and more than one request to a home, each naming whole attempts in the
  order of positions, as many as fit, with `k` at 478 and a configuration value and each
  attempt's round reported (5e5b), and the fetch window, up to 16 fetches of a staging at once
  within the bound, a root too large for its share fetched again (5e5c, L2311), and more than a
  request holding, an attempt awaiting more OIDs than `k` named `k` at a time with each next
  request at once, and a staging's turn after a reply costing as many steps as its homes, not its
  OIDs (5e5c, L2317), and further waits — one begun while another home holds a fetch back, an
  attempt ahead that begins to wait later named first, an answer from before a commit deciding no
  later key — and a chain behind a lagging replica awaited once (5e6, L2312, L2314, L2316, L2319;
  v1.6 describes these cases with a lagging replica and moves their collected members to §7.5),
  and the leader's optional cache of verified objects and facts, off by default, which changes no
  outcome and no count toward the bound, spares from early shedding an attempt whose declaration
  it holds, and loses what a rise of the floor refuses (5f, L2226, L2227, L2252, L2273, L2328),
  and an answer that a rise of the floor drops named again by the next request (5g, v1.6's 'A
  second wait in the same pass', L2313). §7.5's cases of collected members (L2605 to L2608) are
  not run: deletion is disabled at the gate (ADR-T01, finding 8); L2290's cache of ranges is not
  built. §7.8's staging model runs on
  `stateright`, written apart from the implementation, with every staging fault of its list
  found. A strict query declares what it reads at other homes and is staged as a request is
  (5h1, L2329–L2333), and an evaluation of it serves only the joined deliveries that arrived
  before every changeable fact it relied on was requested, the others staged afresh (5h2,
  L2346–L2358), and §7.2's remaining query and staging cases run (5h3, L2334–L2340, L2361).
  §7.8's query model, written apart as well, checks the query cases (L2839, L2840). A node
  process runs a replica of each home of its group (5i1) and stages across them, with lookups at
  the authority's process (5i2); a staged read, an observation and a lookup commit across
  processes through a leader's crash, the checker accepting the history (5i3). TM5 claims Phase
  0b's staging half under the profile's version 2
  ([docs/conformance-0b.md](docs/conformance-0b.md)), the trust layer's half waiting for TM7;
  the checker written apart does not decide most of TM5's simulated histories yet (below,
  'Left open by TM5').
- TM6 is complete (2026-12-15 to 17): Phase 0c's step, claimed under the profile's version 5
  ([docs/conformance-0c.md](docs/conformance-0c.md)), Phase 0 as a whole waiting for TM7 and
  `CodeControl` (T61). Built: certified coverage and retired ranges, the horizon and pins, the
  bound on open sessions at the authority and at a home, and the outbox lifecycle against a test
  journal and a test recipient with reconciliation, its quotas and §7.3's drain test with its
  repeat (below, 'TM6: Phase 0c'). Two of §7.3's runs were named as not yet run (T66), the next
  slice, 6n: L2537's late commit across a change of leader, which needs eligibility held per entry
  (run 2026-12-17), and steps 1 to 12 under leaders that do not stay, in both regimes of terms (run
  2026-12-18; it found and fixed two faults of the port).
- TM7 is complete (2026-12-24 and 25): the security layer, Phase 0b's other half, claimed under the
  profile's version 6 ([docs/conformance-0b.md](docs/conformance-0b.md), 'The trust layer'). Phase 0 as a
  whole waits for `CodeControl` alone (T61).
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
| TM5 | Phase 0b's staging: several homes | §7.8's staging model; §7.2's staging cases | done 2026-12-05 |
| TM6 | Phase 0c | the outbox lifecycle against the test journal and recipient | done 2026-12-17 |
| TM7 | The security layer (§6.5), and machines beyond one | the `TS` vectors, the two-peer run and the cases of §7.10 | done 2026-12-25 |
| TM8 | The merge with `main` | one full check on the exact tree; the hood as separate commits | next; the administrator agreed to it for when TM7 is closed (T71) |

## Left open by TM3 and TM4

- **A session's close across processes** came with TM6 (slice 6k; the profile's difference 21).
- **A simulated case that stops its world**: `TesseraGroupCase`'s `tearDown` stops none of the
  world's actors, harmless under the test runner (a process a test) but not for many cases in
  one process.
- **What the checker does not judge yet** ([docs/checker.md](docs/checker.md)): the disposition
  period, a close's evidence beyond the session's record, the inclusion lag itself (no wall time
  in a history), and the details `shop-1` leaves open.

## TM5: Phase 0b's staging, several homes

The staging half of Phase 0b (T49). The trust layer's half (enrollment, renewal, key rotation,
the rises of the floor after the first, revocation, re-attestation, relayed signed statements)
is TM7's; a rise of the floor comes in TM5 as the stub suite refusing a signer. It brings, in
this order:

- several homes in one group: a checkpoint per home, the group's log compacted through the
  lowest cut of its homes, administrative `HomeCreate`, a static directory, the history format's
  version 3 with the checker for it;
- declared dependencies (`reading:` and `testing:`) and their staging by closure bundle before
  the slot, the supplier's statements checked through the trust seam, the staged-byte bound,
  `UndeclaredRead` and `CrossHomeTransaction`;
- several groups in the simulated world (T50), so that a supplier's group can be silent or
  loaded while the staging home's is not;
- the staging deadline, staging places, probes and early shedding;
- observations of publication and lookups at the identity authority, attempts that await
  publication, `NotYetPublished` and `ObjectGone` for another home's objects;
- the optional cache of verified objects and facts (T51);
- a rise of the floor that drops what was staged under a refused signer;
- strict queries with declared dependencies;
- one run across processes: two homes of one group on three node processes (T52);
- §7.8's staging and query models in stateright, written apart from the implementation.

§7.2's staging cases come with these, among them those moved here by name: `UndeclaredRead` from
a deposed leader, and a leader replaced between an attempt's staging and its evaluation. The
batch reruns run in the model; the implementation keeps `maxBatch = 1`.

## Left open by TM5

- **Several groups across processes**, and fetches from another node's replica (T52: TM5 runs
  one case across processes).
- **L2290's cache of ranges** (above).
- **TESSERA v1.6** (2026-12-05), in slices: 5k, L2312's added assertion (done) and L2316's repeat
  without a collection (done in 5m); 5l, an observation that follows an observation where nothing
  else waits, the NoOp dropped (done); 5m, routing by range reservation records, a lookup's range
  dropped when the floor refuses its answer, early shedding only for ranges the leader holds (done);
  5n, fit on what staging counted, fact charges included (done); 5o, a status that names its answer
  alone (`RetiredRequest`'s disposition from the retirement evidence), the entry type
  `PublicationObservation`, and the failing-home cases under one group (done); 5p, what a rebuilt
  voter keeps of its vote (done); 5q, the dependency set of the own home's objects read, with a read
  set (hood item H14: `Transaction recordReads`, `readObjects`), and the history format's version
  5, which carries it and types `publicationObservation` (done). The models and the oracle follow
  apart (T27).
- **What the history format could not decide** (done, slice tessera-checker-gaps, 2026-12-15):
  the format's version 6 carries the identity authority's further reservations as events, so that
  an OID of a range the home's log does not hold resolves to the home it was reserved to, and
  `shop-2` names the request `republish:`; the simulated runs write it, and the checker written
  apart reads it (T27).
- **The cost of a publication**: a turn that publishes 9,999 objects takes about 8 s in the image
  (0.7 ms an object, linear), past a test's step budget, so the dependency bound's case scales the
  bound (slice 5q). Measured apart for 2,500 small objects: building the versions about 86 µs an
  object, encoding them 86 µs, decoding 124 µs, installing 82 µs, and a turn encodes and decodes
  each more than once (the turn's entry, the log, the apply, the bytes kept). What the codec and
  the apply path could save is to be measured.

## TM6: Phase 0c

Reclamation at scale and the outbox (§7.1 L2059), claimed as Phase 0c's step (T61); `CodeControl`
gets a milestone of its own after TM7. The administrator's decisions T61 to T64 set its scope: one
run of each half across processes (T62), §7.6's outbox cases in the gate (T63), Appendix A's counts
without a scaling clause scaled in the suites with one run at the profile's count (T64). Slices:

- **6.0** main's batch with D190 merged.
- **6a** runs and certified coverage (done 2026-12-15: `TesseraIdRuns`, RSC, the coverage of one
  session that v1.6 puts in 0a; the authority certifies a range of closed sessions).
- **6b** the authority's open and closed runs, expiry as its clock advances, its bound on open
  sessions, the wire's records for a close and a certification (done 2026-12-15).
- **6c** a home asks the authority for certifications (at its interval, past its count, at a new
  leader's readiness; done 2026-12-15, the format's version 7 with it).
- **6d** retired ranges, the horizon and pins (done 2026-12-16: SRR, the records of runs, the
  format's version 8 with it; step 7's count of session-retirement records and step 9's expanding
  run). The record bullet of 'Checkpoints withheld' is 6d2a's (done 2026-12-16). 6d2b, two ledger
  cases of 0a that TM4 did not build: 'Leaders that do not stay' in both regimes, each term's
  waiting tail and §1.5's two examples, late waiting and the ledger's broken variants, and 'A
  delayed anchor' but for L2537's late commit across a change of leader (done 2026-12-16), which
  needs eligibility held per entry in the simulated Raft node and is 6n's; so is the sequence of
  steps 1 to 12 under such churn, a gate run apart from the suites (T66).
- **6e** the bound on open sessions at a home (done 2026-12-16).
- **6f** the history format's version 7 and its checker, written apart (T27) (done with 6c and
  6d: versions 7 and 8 of the format, and the checker's rounds that read them).
- **6g, 6h** the test journal and recipient (6g done 2026-12-16: the doubles and their cases),
  and the outbox lifecycle at the home (6h1 done 2026-12-16: registration, authorization,
  dispatch, resolution and compaction by OutboxControl entries; §7.3's drain test items 1 to 4; a
  lost reply resolved under the same effect ID; a new leader taking up an earlier attempt; the
  history format's version 9; 6h2 done the same day: the recipient without idempotency,
  UnresolvedDelivery and the operator's reconciliation, a crash between Dispatching and the
  dispatch, the drain test's repeat with a delivery left unresolved (L2511: three `T_retire` in
  a gate run apart from the suites, 1.58 in them, within a test's step budget), and the journal
  made unavailable alone with every voter domain present (L2501)).
- **6i** the outbox quota across a group's homes (done 2026-12-16: the leader's account and the
  reservation before a proposal; 6i2 done 2026-12-22: the per-home storage quota beside the
  store's shares, room asked for when a store refuses an entry, and §7.3's general exhaustion with
  concurrent homes and entries of the largest size, L2514 to L2521); **6j** §7.6's outbox cases
  (done 2026-12-16); **6k** the runs across processes (6k1, a session closed at the authority's
  process and its range compacted across processes, done 2026-12-16; 6k2, the journal's process
  and the drain test's item 4 across processes, done 2026-12-17); **6l** the models (done 2026-12-17: the reclamation
  model and the outbox model, each with its faults); **6m** a journal that does not know an item
  (v1.6's third draft, §6.4.1 L1631: the item to `UnresolvedDelivery`, never registered again;
  done 2026-12-17); **6z** the close-out and the conformance report, with the gate runs apart
  from the suites (done 2026-12-17: the drain test's repeat at three `T_retire`, and the runs at
  the profile's counts, T64; the administrator's decision T66, 2026-12-17: §7.3's steps 1 to 12
  under leaders that do not stay, in both regimes, and L2537's late commit across a change of
  leader, which needs eligibility held per entry, are named not yet run and come as the slice
  after the close-out, 6n, with the outbox model taught L1631's lost registration).
- **6n** the runs T66 named: L2537's late commit across a change of leader, with the simulated
  Raft node's eligibility held from one entry on, the port's new leader and one that ticks at its
  start, and the broken ledger that takes the new leader's first tick for the anchor (done
  2026-12-17); §7.3's steps 1 to 12 under leaders that do not stay, in both regimes of terms, a
  gate run apart from the suites (done 2026-12-18; it found and fixed two faults of the port, a
  checkpoint's allocation cursors and a new leader's certification at its election); the outbox
  model taught L1631's lost registration (T27; done 2026-12-17, four findings against the text
  sent to the administrator) and v1.6's fourth draft (done 2026-12-18, three findings more).
- **6o** the history format's version 12, with the checker's part written apart (T27; done
  2026-12-23): the attempt and the time of sending of a recipient's call, so that a deposed
  leader's late packet is judged by the attempt it was sent under (left open by 6j); requests with
  many effects and with new objects kept without a publication (left open by 6i2); and
  `publishPriceList: c of: s` stated as it is, `c + 1` objects published. No simulated case is left
  out of the checker's histories any more but the counterexamples run on purpose.

## TM7: the security layer

Built on 2026-12-24 and 25. The trust suite `TS-1` (H8) stands behind the seam
that exists since TM1, in place of the open stub suite: TLS from `rustls` over pure-Rust primitives,
linked in every `manytalk` (T67, T68), with private keys in files of a directory only their owner reads
(T69). The simulated world and the histories keep the stub suite.

| Part | Slices | State |
|---|---|---|
| The suite, its vectors, keys and secrets in files | 7a, 7b | done |
| Secure channels between all processes, and what each role may ask for | 7c, 7d, 7n | done |
| The issuer, enrollment, renewal, the floor, revocation | 7e to 7g | done |
| Key rotation, the authority's own among them | 7h | done |
| Statements signed once for each run of closed sessions (T65) | 7i | done |
| The model of machine trust, written apart (T27) | 7k, 7o, 7r | done; it follows the twelfth draft, and the thirteenth changed nothing in it |
| Addresses beyond loopback, long and slow paths, runs on several machines (T70) | 7l, 7m, 7p, 7r | done |
| The second peer, written apart, and §7.10's two-peer run | 7j, 7o | done |
| What the tenth to the twelfth draft ask | 7o, 7r | done |
| What the thirteenth draft asks, with the profile's version 7 | after TM7 | done |
| §7.10's cases, sentence by sentence | 7z | done |
| The profile's version 6 and the conformance report | 7z | done |

**Left for later**, since both are about speed and change no answer:

- **A node that nobody asks for anything takes about half a processor core.** Its loop starts a pass
  every 5 ms (`TesseraNodeLoop passMillis`) to look at the inboxes of its replicas, since the wait
  for its connections does not end when one of them gets something. A wait that both end would let
  it sleep until its next heartbeat.
- **A voter writes the entries of one message one by one**, each synced by itself (`TesseraFileStore
  append:acceptedIn:by:`). On a Mac that is 4.7 ms an entry, 4.3 of them the sync; eight in one write
  take 0.6 ms each. A voter that comes back after a long absence is held up by it: it took in some
  200 entries in 3 seconds, and until then nothing commits where another voter is gone.

## TM8: the merge with `main`

The administrator agreed on 2026-12-25 that TESSERA merges once the security layer is closed (T71). Main
is merged in, and one full check passes on the exact tree. The branch also delivers:
- the hood as separate commits, each with its ADR amendment;
- ADR-T01 and the decisions T1 onward, listed for their ADR and D numbers;
- the extension's tests in `scripts/check.sh` under both executors, added by the merge itself:
  main's check cannot run them before (the administrator, 2026-12-15); until then every push of
  the branch runs them from the files under the reference executor, the parallel one and two
  workers;
- the hood's entries from [CHANGELOG.md](CHANGELOG.md), copied into ManyTalk's changelog;
- the `tessera` plugin beside `manytalk`.

Main and the administrator own the README's status, ManyTalk's roadmap and the conformance
statement. TESSERA is maintained on `main` afterwards.

## After the merge

Left by the review of ManyTalk 0.10.0's new features (2026-12-26; ADR-T01's last notes):

- **TESSERA's messages inside `Transaction atomicNested:`.** `enqueue:`, §1.1.3's three primitives and a read of
  another home's object are signals that the home's handler answers, and a nested transaction lies between.
  A restart that the home establishes around the turn, and that the messages ask for, reaches past it, and
  past a handler of the application that takes a refusal (R5.6, R5.7). [guide.md](docs/guide.md) names the
  limit until then.
- **A restart `#sendAgain`** where a request got no answer: a handler anywhere above sends the same request again
  under its key, which it never sees and cannot change by mistake.
- **A key that has no place, refused by the home that runs the turn.** Every replica counts what the hashes of an
  entry read, and leaves a key without a place where they read too much ([modelling.md](docs/modelling.md)).
  The leader could count it before it logs the entry, and refuse the request.
- **A `hash` of an application's class that never ends** holds up the application of an entry, where no work
  bound counts. One that fails is caught.

## Hood items still to build

Built so far: H1 to H6 and H8 to H14 (see
[CHANGELOG.md](CHANGELOG.md)).

| Item | What | When |
|---|---|---|
| H7 | Waiting on many long-lived peer links without one pool thread each | on evidence |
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
| TM5, TM7, done | updated for staging and for the security layer | updated |
| TM8 | — | the plugin beside `manytalk`; `manytalk`'s language and concurrency skills told of the third root and the turn |

## Open questions on the specification's text

The findings against TESSERA's text that the branch collected for the administrator (ADR-T01's
notes of TM2, TM4 and TM5) are answered by v1.6 (2026-12-05), committed unedited; what they ask of
the port is under 'Left open by TM5'. Those of TM6 and slices 6n and 6o are answered by v1.6's
second to ninth drafts (2026-12-15 to 23), TM7's first nineteen by its tenth (2026-12-24, with edition
17 and `P0-default-23`), sixteen more by its eleventh and twelfth (2026-12-25), and the two of the review
before the merge by its thirteenth (2026-12-26, with edition 18 and `P0-default-24`). Three against the
thirteenth are open: a value nested to the encoding's bound cannot be recorded (38; difference 35 of the
[profile](docs/profile.md)), and two of wording (39, 40).
