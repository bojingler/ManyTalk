"Conformance tests for ordinary borrowing (spec §4.11, §4.13.4, §4.14, §4.15–4.16, §6.8.7;
ADR-018 B, M.1; docs/maintain/conformance.md 'Stage 4 plan'): the stage-4 borrow bullets of §34.3.
ConformanceBorrowTest covers read-only shared capabilities against read-only borrows of shared
storage (F-34.3-018), the owner's retained alias faulting while an exclusive borrow lives
(F-34.3-019), every alias refused a write while a read-only borrow lives (F-34.3-020),
establishment that fails without a child or a lease (F-34.3-021) and the mandatory return under
cancellation and cleanup failure (F-34.3-022); ConformanceDisjointPlanTest covers disjoint plans
refused before any callback (F-34.3-023) and sequential lending without overlapping grants
(F-34.3-024), and an empty range that overlaps nothing (F-34.3-235, F-34.3-236);
ConformanceFormerMemberTest covers the members of a subregion once it has been unregistered
(F-34.3-867, F-34.3-868);
ConformanceSelectedRegionTest covers a region that is selected as an allocation domain while it is
sealed, transferred or lent, what is never its member, and what a settled child may leave in it that
cannot be transferred (F-34.3-255 to F-34.3-266, F-34.3-459,
F-34.3-523, F-34.3-525 to F-34.3-530); ConformanceWithheldCauseTest what a failure's description says
of a cause that the describing execution may not read, and ConformanceWithheldFailureTest of an exception
that it may no longer read (§19.11.5; F-34.3-865, F-34.3-866). ConformanceBorrowCase is the shared harness.

Lendable data lives in explicit OwnedRegions — a process's default region has no control, so
nothing in it can be registered or lent (ADR-018 open question 13) — registered as subregions,
ranges or the whole region, and every borrow travels in the one under: plan of the fork or the
collection (ADR-013). Children report through SharedStorage logs and class-side helpers, never
through the test case or other storage the owner did not lend them (ADR-018 B.4). The interleaving
rows (F-34.3-019, -020, -022) are one method per order, each with a ScheduleScript named after
its order; their scripts bind process roles a child gives itself (Process >> name:) and the
runtime-internal checkpoints #leaseReturnBeforeAcceptance and #leaseReturned (ADR-018 I).

WS-D4 wrote them in its round 1 as the specification demands, as skeletons that skipped until
WS-A6's grants and returns and WS-F3's plans in structured operations landed; every test runs
since WS-F3.6 (ADR-018 N)."
Package { #name : #'Conformance-Borrowing', #requires : [ #SUnit, #'Kernel-Tests', #'Kernel-Structured', #'Kernel-Ownership', #'Kernel-Shared', #'Kernel-Concurrency', #'Kernel-Transfer', #'Kernel-Actors' ] }
