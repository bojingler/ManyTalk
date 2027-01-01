"Conformance tests for shared storage and transfer (spec §4.14, §4.17–4.20, §33.5; Companion §1,
§5; ADR-011 C, E; docs/maintain/conformance.md 'Stage 2 plan'): shared writes rejected before mutation
(F-34.3-017; since M5 also into a shared region's object and into a var class variable of region
0, ordinary and inside a transaction — ADR-019 Q.3, two skeletons of WS-D5 that run since WS-A9.4
and WS-T2.2, the second over the fixture ConformanceSharedBinding), the owner-bound storage control, globals as shared storage (ADR-011 E.3), shared
references surviving their manager (C-6-003), transfer-unit definition and dissolution, and the
endpoint rows — the races of publication, claim and recipient termination (F-34.3-011), mutation
after unit definition (F-34.3-026), cancellation around claim acceptance (F-34.3-028), repeated
claims (F-34.3-029), the sequential orders of claim and abandonment (F-34.3-030, companion of the
Rust race), recipient termination while the producer is pending (F-34.3-031), late completion
after abandonment (F-34.3-032), managed discard's observable consequences (F-34.3-033, companion
of the Rust barrier assertion; since M4 also the retained alias of a structured borrower after
its lease returned, ADR-018 M.2, a skeleton of WS-D4 that runs since WS-F3.6),
no implicit claim (F-34.3-112), the transfer receiver as a non-authorizing capture (F-34.3-146),
and the stale-assessment rows (C-6-010, C-6-015, C-6-016).
Interleaving rows use runSchedule:during: with one method per order and the runtime-internal
checkpoints #escrowPublishBeforeAcceptance, #escrowPublished, #claimBeforeAcceptance,
#claimAccepted and #abandonBeforeAcceptance of ADR-011 A.1. The endpoint tests are written against
ADR-011 C.4–C.6 and H.3 (TransferReceiver new/state/claim/abandon, futureTransferTo: answering the
receiver per §8.11.3, Task execute:transferTo: where the producer's outcome is asserted,
TransferResult build:/root:unit:) and pass since M2 round 2; the §33.5 construction helper
TransferResult build: has its own TransferResultBuildTest (R-33.5-01). ReceiverTerminationTest has
the end of a receiving process beyond the scripted orders: however it ends, whatever its producers
do, and how many there are (§4.20.4). ConformanceTransferUnitTest, ConformanceUnitHoldersTest and
ConformanceUnitHeldOutsideTest have what a transfer is judged by, every member of its unit whoever holds it (§4.17.4), the
last one where that is an earlier owner, with the fixtures
ConformanceTransferUnitCase and ConformanceUnitKeeper, an actor."
Package { #name : #'Conformance-Transfer', #requires : [ #SUnit, #'Kernel-Shared', #'Kernel-Transfer', #'Kernel-Ownership', #'Kernel-Concurrency', #'Kernel-Structured', #'Kernel-Actors', #'Kernel-Transactions' ] }
