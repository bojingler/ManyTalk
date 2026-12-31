"Conformance tests of restricted Level 0, specification stage 7 (spec §21–26, §2.2–2.5, §4.15.6,
§4.16.1, §34.3; ADR-022 F, K.2, K.3; docs/maintain/conformance.md 'Stage 7 plan'): the two stage-7 rows of
§34.3 and the stage-7 gate's checks beside the matrix, every test run only under the session flag
manytalk --level0 — without it each skips, saying so, as a test the plan flags level0 may in the
oracle's run (K.4) — and under both executors, the reference executor with the flag being the
deterministic form (A.2, F.4).

The rows:

- LevelZeroHashTest: F-34.3-191, 'identity hash observed inside a speculative attempt, then
  validated at acceptance', four legs — the hash an attempt observed is the hash after
  acceptance, every bucket it chose standing (sunit); the hash surviving a collection while the
  attempt is held (order hashSurvivesAcceptance); a dropped attempt's keys gone and the inline
  re-execution's standing (droppedHashIsGone); a code change dropping the result at acceptance,
  the validation acceptance makes (codeChangeDropsAtAcceptance).
- LevelZeroRevocationTest: F-34.3-192, 'borrow revocation racing an in-flight speculative
  access', three legs at the boundaries the restricted form draws, borrowed storage out (K.2's
  stance) — a borrower's in-flight attempt dropped by its cancellation before its lease returns
  (revocationDuringAttempt); a send with a lent operand never accepted, the datum read inline
  under the grant (sunit); an owner's in-flight attempt resolved before its fork's exclusive
  grant is accepted (grantAfterInFlightAttempt).

The rows that are not rows (F.6, K.3), each a class: Level0OperandTest (§25.2's operand kinds, one
test each: the operation resolves a deferred operand before its effect), Level0BarrierTest (one
test per row of E.1's barrier table: the operation resolves the live attempts first),
Level0ProgressTest (§26: a thrashing workload, the helping path, one worker, a loop without end),
Level0WorkloadTest (the differential form, F.2: a seeded Level0Workload's digest under the flag
equal to its digest inside RuntimeDiagnostics withoutLevelZeroDo:, the flagged run having
attempted) and Level0DiagnosticsTest (§21.6, §31; N.1, N.3: the levelZero record, a Level 0
attempt listed by attempts, withoutLevelZeroDo:) and, since slice WS-L1c, Level0LibraryTest (the
library's hot paths — String >> , through the builder's primitives, SortedCollection >> add:,
Bag >> add: — inside an accepted attempt) and, since slice WS-K72, Level0SharedCopyTest (a copy of
a shared region's collection: basicIsShared a guard inside an attempt, the copy made inline inside
its transaction), Level0ErrorTest (a fatal error of the continuation while an attempt lives:
met again with none live, or never) and Level0WaitTest (a wait while an attempt lives: resolved
before the process waits). Level0Workload is the seeded value of F.3's
pure workloads, whose digest tools/level0_diff.py also compares between sessions (manytalk run
under --reference without the flag, the oracle, against --level0 under either executor);
Level0WorkloadRun the driver of one run, an ordinary object whose methods all run inline, sending
F.3's families of kernels as candidate sends; Level0Kernels the kernels — numeric, sequence,
string, hash, signalling and guarded pure methods, class-side and instance-side, and the shared
cell Tally an attempt may not read —; Level0Case the shared harness (the flag's guard, the
predictor forgotten, the record's fields, the trace, the issuing process isolated in a task named
for its role); Level0Fixture the pure methods the tests send and the identity object whose field
an attempt may not read.

WS-D8.1 wrote every test in M8's round 1 as a skeleton (ADR-022 K.2; ADR-020 S's practice): each
assertion written, and as its first statement a skip naming the slices it waits for — 'needs
WS-L1.1 (ADR-022 L)' for the mechanism of WS-L1.1 (candidacy, the attempt, acceptance, the drop
and the rewind, the barriers, the counters), WS-L1.2 beside it where a test holds a helper's
checkpoint, reads Level 0 attempts from attempts, needs withoutLevelZeroDo: or the predictor's
suppression, WS-D8.2 where it needs the workloads —; the slice that merges the last of them
removes the line without touching the test. WS-D8.2 (round 2) filled the workloads
(Level0Workload, Level0WorkloadRun, Level0Kernels) and Level0WorkloadTest's four family tests,
and runs the rows and the package in the stage-7 gate, scripts/stage7-gate.sh, with the
differential check tools/level0_diff.py (ADR-022 K.4). conformance_sync.py links the rows' tests,
their pragmas <conforms:
'F-34.3-191'> and <conforms: 'F-34.3-192'>; the other classes carry none, being no rows.

Since M9 the package holds broader Level 0's tests too, specification stage 8 (spec §23, §24.4,
§26, §34.3; ADR-028 K.5, N.2, N.3; docs/maintain/conformance.md 'Stage 8 plan'), every one run only under
manytalk --level0=broad (Level0Case >> requireBroadLevelZero) and under both executors:
LevelZeroPrefixTest, the rows of the irrevocable prefix and of segment-wide coordination
(F-34.3-127 to F-34.3-130 and R-23.7.5-01, §23.7.5's normative transition example), and the
stage-8 gate's checks beside the matrix — Level0SegmentTest (the tracking undone by recovery,
G.1's safety list, I.1's barriers under broad, B.4's bound) and new legs of Level0ProgressTest
(a busy writer, B.7's handshake, one worker), Level0WorkloadTest (K.3's chain kinds and the
interfering workload) and Level0DiagnosticsTest (the chain's counts, the predictor's reset).
WS-D9.1 wrote them in M9's round 1 as skeletons, each skipping first with the slices it waited
for — 'needs WS-L2.1 (ADR-028 O)' for the rows, WS-D9.2 beside it for the not-rows, WS-L2.3 where a
leg needed the predictor's lessons or its reset —, the slice that merged the last of them removing
the line; no such line is left since WS-L2.3. Level0Fixture gained slowPure:, the callee whose segment runs on beside it. WS-D9.2
(M9's round 2) filled the not-rows against the chain as built and removed their lines, added
Level0Workload seed:kinds: (K.3's chain kinds, Level0WorkloadRun's stores, shared and recovered
families) and Level0InterferenceWorkload (corpus choice: chains and writers over a few shared cells,
unique values, K.3's invariants checked by the workload itself under either executor, and its
level0-trace log checked by tools/level0_diff.py trace, K.2)."
Package { #name : #'Conformance-LevelZero', #requires : [ #SUnit, #System, #'Kernel-Collections', #'Kernel-Concurrency', #'Kernel-Structured', #'Kernel-Ownership', #'Kernel-Shared', #'Kernel-Transactions', #'Kernel-Actors', #'Kernel-Exceptions', #'Web-Server' ] }
