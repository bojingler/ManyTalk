"Conformance tests for delegated allocation (spec §4.21–4.23, §27.6.3; ADR-018 C, M.1;
docs/conformance.md 'Stage 4 plan'): the stage-4 rows of the §34.3 bullets 'Delegated
allocation', 'Required illustrative outcome' and 'Recursive allocation delegation', 29 rows.

- ConformanceAllocationLeaseTest: F-34.3-092 to F-34.3-101 and F-34.3-104 (§4.21; ADR-018 B.4
  step 5, C.1–C.4) — a borrowed slot refusing a child-private store; destination ownership and
  identity of what a lease allocates; constructors inheriting the selected lease; allocations
  outside the lease staying the child's; constructor and primitive fills validated for the
  destination; an ineligible request establishing nothing; whole-region and read-only grants
  against growth; ordinary failure and cancellation keeping an inserted node. Interleavings
  ownerReadsInstalledFreshNode, siblingReadsInstalledFreshNode and
  cancelledChildHoldsLeaseInCleanup.
- ConformanceTemporaryFootprintTest: F-34.3-134, F-34.3-136 (interleaving
  builderAliasDuringRangeBorrow) and F-34.3-137 (§4.23; C.7) — batches established all or none,
  the builder's alias faulting on a lent range, a descendant's descriptors dying with its lease.
- ConformanceRedelegationTest: F-34.3-140, F-34.3-141 and F-34.3-158 to F-34.3-172 but 168 and 169
  (§4.22; C.1, C.4–C.6, C.8) — depth bounding lease edges only, the explicit local fallback, depth
  checks before acceptance, copied leases unusable, no partial descendant authority, fresh
  footprints excluding ancestors and siblings, consolidation without relabelling, results
  consumed after settlement, partial progress kept, one quota per lease tree, whole-region grants
  and sealing at every depth. Interleavings siblingReadsDescendantFreshNode,
  ownerExcludedUntilOutermostReturn and cancelTreeWhileDescendantsHold.

ConformanceAllocationCase is the shared harness (logs, faults as data, the owner's graph in an
OwnedRegion, ledger counts), ConformanceGraphNode the node a test grows and ConformanceTreeBuilder
the builder of F-34.3-141's local fallback (§4.22.12.5; not WS-C5's TreeBuilder). These are the
skeletons of WS-D4's round 1: every test skips first, naming the slices of ADR-018 N it waits for,
until round 2."
Package { #name : #'Conformance-Allocation', #requires : [ #SUnit, #'Kernel-Structured', #'Kernel-Ownership', #'Kernel-Shared', #'Kernel-Concurrency', #'Kernel-Transfer' ] }
