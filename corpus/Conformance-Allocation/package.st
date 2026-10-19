"Conformance tests for delegated allocation (spec §4.3, §4.21–4.23, §27.6.3; ADR-018 C, A9, M.1;
docs/conformance.md 'Stage 4 plan'): the stage-4 rows of the §34.3 bullets 'Delegated
allocation', 'Required illustrative outcome' and 'Recursive allocation delegation'.

- ConformanceAllocationLeaseTest: F-34.3-092 to F-34.3-101, F-34.3-104, F-34.3-202 and
  F-34.3-205 (§4.21; ADR-018 B.4 step 5, C.1–C.4, A9.2) — a borrowed slot refusing a
  child-private store under private allocation; destination ownership and identity of what a lease
  allocates; constructors inheriting the selected lease; allocations outside the lease following
  the default allocation lease; private results refused; constructor and primitive fills
  validated for the destination; an ineligible request establishing nothing; whole-region and
  read-only grants against growth; ordinary failure and cancellation keeping an inserted node.
  Interleavings ownerReadsInstalledFreshNode, siblingReadsInstalledFreshNode and
  cancelledChildHoldsLeaseInCleanup.
- ConformanceDefaultAllocationTest: F-34.3-203, F-34.3-204 (interleaving
  ownerReadsInstalledDefaultNode) and F-34.3-207 (§4.3, §4.21.5, §6.8.11; A9.1) — default
  allocations owned by the invoker's selected domain from allocation on, reached by the invoker
  only after the child's settlement, a child's blocks granting no authority over its cells.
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

ConformanceAllocationCase is the shared harness (logs, faults as data, the owner's graph in an
OwnedRegion, ledger counts), ConformanceGraphNode the node a test grows. WS-D4 wrote them as
skeletons in its round 1; they run since WS-F3.6 (ADR-018 N); slice A9 removed the depth rows
(F-34.3-140, F-34.3-141, F-34.3-158, F-34.3-159) with ConformanceTreeBuilder and added the default
allocation rows."
Package { #name : #'Conformance-Allocation', #requires : [ #SUnit, #'Kernel-Structured', #'Kernel-Ownership', #'Kernel-Shared', #'Kernel-Concurrency', #'Kernel-Transfer' ] }
