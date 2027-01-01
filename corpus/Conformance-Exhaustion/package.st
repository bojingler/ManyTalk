"Conformance tests of the required exhaustion rows (spec §27.6.10; ADR-011 G; ADR-018 D.4;
docs/maintain/conformance.md 'Fault injection', 'Stage 2 plan' and 'Stage 4 plan'). ConformanceExhaustionTest
covers the stage-2 rows: rows 1 and 2 of §27.6.10 and §34.3 'resource failure before escrow
publication' (X-27.6.10-01, X-27.6.10-02, F-34.3-027). ConformanceStructuredExhaustionTest covers
the stage-4 rows of structured execution: Companion §6's structured-admission bullets (C-6-011
to C-6-014), rows 4, 5 and 7 (X-27.6.10-04, -05, -07) and a failed operand delivery of a reduction
(F-34.3-407, §12.6), with the operation discriminators of
ADR-018 A.3; written by WS-D4 in M4's round 1 as skeletons, its tests run since the streams they
named landed (ADR-018 N). ConformanceTransactionExhaustionTest covers stage 5's: row 3 of §27.6.10 and
§34.3 'reporting exhaustion preserving rollback and settlement' (X-27.6.10-03, F-34.3-184) — an
abort whose encoding or reconstruction cannot allocate still rolls back and delivers the reserved
TransactionFailure, and an entry whose reservation cannot be allocated is refused before effect
(ADR-019 L.7, the fault operations #failureEncode, #failureReconstruct and #attemptEntry of A.3);
written by WS-D5 in M5's round 1, its tests run since WS-X1.1 and WS-T1.2 merged, and skip without
the cargo feature. Stage 6 adds the children's legs of the same two rows to it (ADR-020 F.5, F.6,
R.3): exhaustion at an atomicNested: layer's boundary delivering the layer's own reservation in the
enclosing attempt, a member's exhausted encoding leaving a minimal aggregate entry with its
contribution discarded and its grant returned, and a layer's entry refused before effect without
its reservation (#nestedEntry); WS-D6 wrote them in M6's round 1, skipping until the slices of
ADR-020 S they named had merged — the layer legs run since WS-X2.1, the member's since WS-A10.2.
ConformanceTransferExhaustionTest covers a transfer that leaves a transaction (F-34.3-689; §18.5;
ADR-040 F.3): a shortage of what it carries is reported at the send, and nothing is allocated after its
first rollback (#transferExtract, #transferPerform). ConformanceRestartExhaustionTest covers the
establishment of an offerable restart (§5.5.2; ADR-041 D): a shortage in the copy of its declaration
establishes nothing (#restartDeclare). ConformanceOfferExhaustionTest covers the offers of a failing
block (F-34.3-752; §19.12.15; ADR-041 H.3): one that cannot be described is missing with a mark.
ConformanceLiveOfferExhaustionTest covers a live restart offer that cannot be posted (§19.12.15; ADR-041
I.2): it lapses, and the failure says that an offer was omitted (#offerPost).
ConformanceLevel0ExhaustionTest covers stage 8's row 6 of §27.6.10, 'After an ordinary Level 0
effect is published' (X-27.6.10-06; ADR-028 F.2), under manytalk --level0=broad in the
fault-injection build: the admission class failing the chain's bookkeeping after a release and
the application class the resumed continuation's next allocation, neither repeating nor
retracting the published write; written by WS-D9.1 in M9's round 1 as skeletons skipping until
WS-L2.1 and WS-L2.4 had merged, run since WS-L2.4. With it every test of the eight rows also
carries the pragma of F-34.3-142, 'every exhaustion scenario in §27.6.10', a row over rows (F.3).
Each test installs a counting governor through RuntimeFaultInjection
failAt:class:operation:nth:during: for its scenario's extent and asserts both the required result
and that the governor fired, so that no injection passes vacuously; footprints are compared
through RuntimeDiagnostics ledgerCounts. The rows pass only in an image built with the cargo
feature fault-injection (cargo build --release --features fault-injection -p manytalk); without it
the primitive answers #notAvailable and every test skips (TestCase >> skip:, the results status
skipped with the message 'needs feature fault-injection'), which tools/conformance_results.py
never counts as passing."
Package { #name : #'Conformance-Exhaustion', #requires : [ #SUnit, #'Kernel-Tests', #'Kernel-Shared', #'Kernel-Concurrency', #'Kernel-Transfer', #'Kernel-Ownership', #'Kernel-Structured', #'Kernel-Actors', #'Conformance-Schemas' ] }
