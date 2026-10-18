# Example 13 — Depth exhaustion without partial child or lease acceptance

Spec: §33.6 item 13, §4.22.1, §4.22.4, §4.22.12.1, §4.22.12.3–4.22.12.4. Executable form:
`corpus/Examples-ProgrammingModel/Example13DepthExhaustion.class.st` (matrix row E-33.6-13).
Run it with `manytalk test --filter Example13`.

## A builder without depth

The owner grants an allocation lease with `AllocationRequest into: region named: #growth`, whose
redelegation depth is 0: the default lease is nondelegable (§4.22.1). The builder can read that —
`remainingRedelegationDepth` answers the accepted remaining depth to the lease's holder only
(§4.22.12.3):

```smalltalk
growth := authority allocationNamed: #growth.
growth remainingRedelegationDepth.                         "0"
```

## The request is refused before acceptance

§4.22.11's builder as written — `TreeBuilder >> parallelBuild:allocating:` — asks for a descendant
lease per child plan whatever depth it has:

```smalltalk
TreeBuilder parallelBuild: plan allocating: growth.        "AllocationDelegationDepthExceeded"
plan children
    parallelCollect: [ :childPlan :each | log at: 8 put: #callbackRan. childPlan payload ]
    under: (AllocationRequest fromLease: growth named: #growth).   "AllocationDelegationDepthExceeded"
```

The collection's plan is validated before the collection is accepted (§4.22.4): a request beyond
the accepted depth signals `AllocationDelegationDepthExceeded`, a distinguishable condition that
is never reported as memory exhaustion (§4.22.12.4). Nothing of the operation was accepted:

- no callback ran (`#callbackRan` was never logged);
- no lease, invocation or scope record was established — `RuntimeDiagnostics ledgerCounts`'
  leases (element 11) and scopes (element 13) are what they were before.

## The builder's own lease is intact

The refusal does not invalidate the issuer's lease or undo its earlier ordinary effects
(§4.22.12.4):

```smalltalk
growth isReturned.                                          "false"
(TreeBuilder build: plan allocating: growth) subtreeSize.  "7"
```

`TreeBuilder >> build:allocating:` checks the depth before it chooses its branch and builds the
whole subtree locally, under its own lease (example 28). A depth bounds lease edges only — not
allocations, recursion, sibling count or memory (§4.22.12.1): a depth-0 lease may allocate,
use its fresh storage, establish temporary footprints and compute; it cannot issue another
allocation lease.

## Why this matters

A depth exhaustion is an application-visible decision point, not a resource failure: the
program learns it before anything was accepted and can take the local branch, ask its owner for
more, or report. An already accepted operation is never affected — a failed new plan does not
cancel or roll back children another operation accepted (§4.22.12.4; Conformance-Allocation's
F-34.3-158 checks that leg).
