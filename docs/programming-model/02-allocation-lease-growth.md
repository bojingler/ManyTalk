# Example 2 — How an explicit allocation lease permits ordinary graph growth

Spec: §33.6 item 2, §4.21.1–4.21.5, §4.21.9, §4.21.11. Executable form:
`corpus/Examples-ProgrammingModel/Example02AllocationLeaseGrowth.class.st` (matrix row
E-33.6-02). Run it with `manytalk test --filter Example02`. Written against the allocation
leases of ADR-018 C.

## The plan of §4.21.11

The specification's combined interface:

```smalltalk
TaskScope run: [ :scope |
    scope
        fork: [ :authority |
            (authority allocationNamed: #growth) allocateDuring: [ borrowedNode child: Node new ] ]
        snapshotting: #(borrowedNode)
        borrowing: { BorrowRequest exclusive: childSlotFootprint }
        allocating: { AllocationRequest into: ownerRegion named: #growth }.
    scope join ]
```

In the corpus the three facets become one `under:` argument (ADR-013) and the snapshot clause
disappears — `parent` is an assign-once binding, imported by copy (ADR-012):

```smalltalk
scope
    fork: [ :authority |
        (authority allocationNamed: #growth) allocateDuring: [
            parent childAt: 1 put: (ExampleGraphNode payload: #child slots: 1) ] ]
    under: (BorrowRequest exclusive: slot) , (AllocationRequest into: region named: #growth)
```

`,` composes the two requests into one `CapturePlan`; the child, its borrow and its lease are one
acceptance (§4.21.3).

## Inside the lease

`authority allocationNamed: #growth` answers the child's `AllocationLease` — the child's
`ChildAuthority` holds the leases its plan granted. `allocateDuring:` makes the lease the default
allocation domain of the child's process for the block (§4.21.4): every object the code allocates
there, by the constructor too, is *fresh* storage that belongs to the owner's region from allocation
on (§4.21.5). While the lease lives only the child reaches it — the owner is excluded through every
alias. The child's blocks and the exceptions it makes are not part of it: they stay the child's own,
whatever is selected (§4.21.4).

So the store passes: the node is an object of the slot's own domain, which is what a store under
a lease is validated for (ADR-018 B.4 step 5). The owner's graph grows by an ordinary assignment.
A fresh node may still not keep the child's private objects: the plan also asks for private
allocation (`AllocationRequest private`, §4.21.2), so `private`, allocated outside
`allocateDuring:`, is the child's own, and `node childAt: 1 put: private` is refused with
`BoundaryViolation`, because the node is the owner's (§4.21.7: a constructor under an explicit
lease cannot silently retain child-private storage in a parent-owned result). Without private
allocation the child would allocate `private` under its default allocation lease, in the owner's
domain, and the store would pass — example 30 grows the graph that way, without an allocation
plan.

## Returning a lease early

A child may give a lease back before it ends, with `lease return` — but not one it is running on
(§4.21.9), and not inside a transaction (§4.16.1). So end the body first, and then return the lease:

```smalltalk
node := growth allocateDuring: [ ExampleGraphNode payload: #child slots: 1 ].
borrowedSlots at: 1 put: node.
growth return.                      "the owner reaches the node from here on, the child no longer"
```

- Inside `growth allocateDuring: [ ... ]`, also where an inner `allocateDuring:` has selected another
  domain, `growth return` signals `OwnershipError`, and the lease goes on as before.
- `AllocationDomain defaultLease return` always signals `OwnershipError`: the default lease holds what
  the child runs on, and returns when the child settles.
- Inside `Transaction atomic:` the return of any lease, a borrow's too, signals
  `TransactionEffectError`. Return it before the transaction or after it; after a retry or an abort
  the lease is still there.

After the return the child's other work goes on: its blocks, the exceptions it made and what it
allocates outside the lease are its own. Only the nodes built under the lease are out of its reach.

## After the join

When the child settles, the borrow and the lease return before its outcome is published (§4.21.9;
ADR-018 D.3). Return changes neither identity nor membership nor ownership:

```smalltalk
installed := child value.
installed == (parent childAt: 1).                                   "true: the very node"
(region registerRangeOf: installed from: 1 length: 1) isValid.      "true: a member of the region"
installed childAt: 1 put: (ExampleGraphNode payload: #grandchild slots: 0).   "ordinary ownership"
```

The child could answer the node as its result because the result is judged by the owner's
authority once the child's grants have returned (ADR-018 E.7): fresh storage of a lease the child
held is the owner's then. No transfer protocol is needed — destination ownership existed from
allocation on (§4.21.9, §11.4).

## Why this matters

- Allocation and access are separately authorized: the borrow authorizes the slot, the lease the
  allocation. Neither implies the other, and neither is inferred from lexical nesting.
- Without the explicit request the child allocates under its default allocation lease, and the store
  still passes (example 30). With `AllocationRequest private` in its place
  `ExampleGraphNode payload:slots:` allocates in the child's own region, and the store is not
  admissible (example 1, §4.21.11's last sentence).
