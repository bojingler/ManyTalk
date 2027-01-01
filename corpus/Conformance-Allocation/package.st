"Conformance tests for delegated allocation (spec §4.3, §4.21–4.23, §27.6.3; ADR-018 C, A9, M.1;
docs/maintain/conformance.md 'Stage 4 plan'): the stage-4 rows of the §34.3 bullets 'Delegated
allocation', 'Required illustrative outcome' and 'Recursive allocation delegation'.

- ConformanceAllocationLeaseTest: F-34.3-092 to F-34.3-101, F-34.3-104, F-34.3-202,
  F-34.3-205, F-34.3-507 to F-34.3-509, F-34.3-511 to F-34.3-514, F-34.3-516, F-34.3-517 and
  F-34.3-609 (§4.21, §28.2; ADR-018 B.4 step 5, C.1–C.4, A9.2) — a borrowed slot refusing a
  child-private store under private allocation; destination ownership and identity of what a lease
  allocates; constructors inheriting the selected lease; allocations outside the lease following
  the default allocation lease; private results refused; constructor and primitive fills
  validated for the destination; an ineligible request establishing nothing; whole-region and
  read-only grants against growth; ordinary failure and cancellation keeping an inserted node; the
  blocks and exceptions of the child staying in the domain where it works, and what of them may be
  stored under the lease.
  Interleavings ownerReadsInstalledFreshNode, siblingReadsInstalledFreshNode and
  cancelledChildHoldsLeaseInCleanup.
- ConformanceAllocationLeaseReturnTest: F-34.3-503 to F-34.3-506, F-34.3-510 and F-34.3-515
  (§4.21.9; B.6 as amended) — the explicit return refused for a default lease and for an explicit
  one its holder is running on, with the fixture ConformanceAskingNotification for a default
  action, and what a permitted return ends and leaves.
- ConformanceDefaultAllocationTest: F-34.3-203, F-34.3-204 (interleaving
  ownerReadsInstalledDefaultNode), F-34.3-207 and half of F-34.3-550 (§4.3, §4.21.4, §4.21.5,
  §6.8.11; A9.1) — default allocations owned by the invoker's selected domain from allocation on,
  reached by the invoker only after the child's settlement, a child's blocks granting no authority
  over its cells, no default lease to ask for under private allocation; and F-34.3-532 to
  F-34.3-535 (interleaving invokerLooksAtStorageLentOn) and F-34.3-543 — what a child's surviving
  allocations may hold and what of it the invoker reaches, and structured operations accepted
  without a plan under a shared region.
- ConformanceBuiltPartsTest: F-34.3-863 and F-34.3-864 (§4.13.2, §4.13.3, §4.22.6; the amendment of
  2026-12-26 to C.4 and C.8) —
  what children built registered in subregions and by ranges, refused while a lease covers it, and
  lent, collected and transferred afterwards.
- ConformanceForeignBlockTest: F-34.3-518, F-34.3-519, F-34.3-521 and F-34.3-522 (§6.8.11, §4.21.9; A9.1 as amended) — what
  is asked of another process's block before its body begins, for a settled child's and for a
  lender's, and in the storage of a returned lease.
- ConformanceTemporaryFootprintTest: F-34.3-134, F-34.3-136 (interleaving
  builderAliasDuringRangeBorrow) and F-34.3-137 (§4.23; C.7) — batches established all or none,
  the builder's alias faulting on a lent range, a descendant's descriptors dying with its lease.
- ConformanceRedelegationTest: F-34.3-160 to F-34.3-172 but 168 and 169, F-34.3-206, F-34.3-208
  and F-34.3-209 (§4.22; C.1, C.4, C.6, C.8, A9.3) — nondelegable leases refusing descendant
  requests and giving children private allocation, children forked under a lease receiving
  default leases beneath it, copied leases unusable, no partial descendant authority, fresh
  footprints excluding ancestors and siblings, consolidation without relabelling, results
  consumed after settlement, partial progress kept, one quota per lease tree, whole-region grants
  and sealing at every level. Interleavings siblingReadsDescendantFreshNode,
  ownerExcludedUntilOutermostReturn and cancelTreeWhileDescendantsHold.

- ConformanceTransactionalAllocationTest (stage 6; ADR-020 H.5, H.6, R.1): F-34.3-102, F-34.3-103,
  F-34.3-105 (interleaving allocationExclusionCoordinates), F-34.3-135 (interleaving
  temporaryFootprintsAcrossRetry), F-34.3-168 and F-34.3-169 (interleaving
  retryDiscardsRecursiveGraph) (§4.21.10, §4.22.9, §4.23.8) — a failed child's delegated
  allocations and installed references discarded, its export refusing them, a transaction-local
  allocation exclusion coordinating an external borrow, temporary footprints dying with their
  lease and with a retry, a descendant's failure discarding its subtree and the contributions
  merged into it, a parent's retry discarding the tentative graph.

ConformanceAllocationCase is the shared harness (logs, faults as data, the owner's graph in an
OwnedRegion, ledger counts), ConformanceGraphNode the node a test grows. WS-D4 wrote them as
skeletons in its round 1; they run since WS-F3.6 (ADR-018 N); slice A9 removed the depth rows
(F-34.3-140, F-34.3-141, F-34.3-158, F-34.3-159) with the M4 ConformanceTreeBuilder and added the
default allocation rows. M6's ConformanceTreeBuilder is the recursive construction of §4.22.11 for
the transactional rows, and ConformanceAllocationFailure F-34.3-103's failure; WS-D6 wrote the
stage-6 tests in M6's round 1, each skipping until the slices of ADR-020 S it named had merged:
F-34.3-168 and 169 run since WS-F4.1, F-34.3-103 since WS-X2.1, F-34.3-102, 105 and 135 since
WS-A10.2 — 105 asserting the error its construction meets, as the owner decided (ADR-020 R.2)."
Package { #name : #'Conformance-Allocation', #requires : [ #SUnit, #'Kernel-Tests', #'Kernel-Structured', #'Kernel-Ownership', #'Kernel-Shared', #'Kernel-Concurrency', #'Kernel-Transfer', #'Kernel-Actors' ] }
