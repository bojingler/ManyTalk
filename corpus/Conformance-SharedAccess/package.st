"Conformance tests of suspended and waiting shared-storage access (D23) and of shared regions of
ordinary objects (D25) (spec §4.11.4, §4.14.2, §4.14.5, §4.15.6, §4.5, §3.3–3.4; ADR-019 I, J,
Q.1; docs/maintain/conformance.md 'Stage 5 plan'): the nine stage-5 rows of the closing bullets of §34.3.
ConformanceSuspendedAccessTest covers AccessSuspended told apart from missing authority and
received by an OwnershipError handler (F-34.3-215), waiting writes proceeding in the order they
began waiting and revalidating when woken (F-34.3-216, two scripted orders), a waiter whose own
or ancestor's grant suspends it failing at once (F-34.3-217) and a cancelled waiting write
(F-34.3-218, scripted); ConformanceSharedRegionTest covers slot accesses of a region object by
several processes (F-34.3-224), stores of owned references refused (F-34.3-225), a read-only
borrow of a shared region suspending every alias's writes (F-34.3-226, scripted), a compound
update under Transaction atomic: never observed in part (F-34.3-227) and allocation by a holder of
the region capability alone (F-34.3-228). ConformanceSharedAccessCase is the shared harness,
ConformanceRegionSlots the fixture whose instances live in shared regions.

Lendable storage is a SharedStorage whose manager lends its footprint, an OwnedRegion's
subregion, or a shared region's whole footprint through its owner-bound control, in the one
under: plan of a fork (ADR-013). Children and waiters report through SharedStorage logs and
class-side helpers, never through the test case; the scripts bind the runtime-internal
checkpoints #awaitParked and #awaitBeforeAccess of a waiting access (ADR-019 P) and the
#leaseReturned of a borrow's return (ADR-018 I).

WS-D5 wrote them in its round 1 (ADR-019 R) as the specification demands; each skipped until the
slices it names merged: WS-A9.1 (AccessSuspended), WS-A9.2 (the waiting forms) and WS-A9.4
(shared regions, over WS-T2.2's striped orecs); the compound update needed WS-T1.2 and WS-T2.2
too. Since WS-A9.4 every row runs.

ConformanceSharedStorageRangesTest covers the registration of ranges of a shared storage's slots
(§4.14.1; F-34.3-853), ConformanceSharedStorageLoansTest their loans outside a transaction (F-34.3-434,
F-34.3-854 to F-34.3-858).

ConformanceCopyTest covers copies and raw instances of ordinary identity objects (§28.2;
F-34.3-606 to F-34.3-608, F-34.3-615 to F-34.3-617, F-34.3-622, F-34.3-624, F-34.3-625), whose
destination is often a shared region, with the fixture ConformanceCopyHook.

ConformanceWaitingSelectionTest covers the accesses that wait inside SharedRegion awaitAccessDuring: (§4.14.5;
F-34.3-436 to F-34.3-441), and ConformanceWaitingAllocationTest the allocations and copies there (F-34.3-442 to
F-34.3-445, F-34.3-610 to F-34.3-614), with the fixture ConformanceCopiedOtherwise."
Package { #name : #'Conformance-SharedAccess', #requires : [ #SUnit, #'Kernel-Shared', #'Kernel-Structured', #'Kernel-Ownership', #'Kernel-Concurrency', #'Kernel-Transactions', #'Kernel-Actors' ] }
