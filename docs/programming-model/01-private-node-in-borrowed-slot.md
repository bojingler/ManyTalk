# Example 1 — Why storing a child-private allocation into a borrowed parent structure may fail

Spec: §33.6 item 1, §4.21.1, §4.21.7, §4.15–4.16. Executable form:
`corpus/Examples-ProgrammingModel/Example01PrivateNodeInBorrowedSlot.class.st` (matrix row
E-33.6-01) with the fixtures `ExampleGraphNode` and `ExampleFault`. Run it with
`manytalk test --filter Example01` (both executors: add `--parallel`). Written against the
grants and borrows of ADR-018 B (milestone M4).

## The owner lends one slot

The owner keeps its graph in an explicit region — only an `OwnedRegion`'s control can register
footprints, so lendable data lives there (ADR-018 open question 13) — and registers the slot a
child may write: child slot 1 of the parent node, a one-slot range.

```smalltalk
region := OwnedRegion create.
parent := region allocateDuring: [ ExampleGraphNode payload: #parent slots: 2 ].
slot := region registerRangeOf: parent from: 1 length: 1.
```

A structured child receives the borrow in its fork's one `under:` plan (ADR-013). The borrow and
the child are accepted together or not at all (§4.15.3):

```smalltalk
TaskScope run: [ :scope |
    scope
        fork: [
            | node |
            node := ExampleGraphNode payload: #child slots: 0.
            parent childAt: 1 put: node ]          "BoundaryViolation"
        under: (BorrowRequest exclusive: slot) , AllocationRequest private.
    scope join ]
```

The specification writes `scope fork: [ ... ] borrowing: requests` (§4.15.3); `manytalk lint`
reports that form and rewrites it to the `under:` form (compatibility row 31).

## What the borrow authorizes

The borrow authorizes *mutation of the slot*: while the child holds it, the child may store into
child slot 1 — a value, `nil` — and the owner's own aliases to that slot fault until the lease
returns. It authorizes nothing else: child slot 2 is not lent, and the child's store there fails
with `OwnershipError`.

It does not authorize the *reference* the child wants to store. The plan asks for private
allocation (`AllocationRequest private`, §4.21.2): without it the child would allocate under its
default allocation lease, in the owner's domain, and the node would install (example 30). With it,
`ExampleGraphNode payload: #child slots: 0` runs in the child's own process-owned region, so the
node is child-private: it belongs to the child's own region and dies with the child's authority
over it. A store under a lease is
validated for the domain that owns the target (ADR-018 B.4 step 5): the slot belongs to the
owner's graph, and a reference into the writer's private region may not enter it. The store fails
with `BoundaryViolation` before it happens — the slot still holds `nil`.

§4.21.1 says it in one line: ordinary borrowing authorizes access to existing storage; it does not
by itself authorize allocating storage owned by the lender. §4.21.7 lists what an installed
reference may never be: a reference to storage the child owns privately is the first item.

## Why it must fail

If the store succeeded, the owner would find, after the join, a node in its own graph that it
cannot read — the node's region is the child's — or the child's storage would have to outlive the
child's authority over it. Either breaks ownership: every object belongs to exactly one domain,
and a reference from one domain's storage into another's private storage exists only through an
explicit protocol (transfer, shared storage, a lease).

The test makes the refusal visible from inside the child (`ExampleFault of:` answers the
exception's class name) and then checks the owner's graph after the join: nothing was installed.

```smalltalk
#(#BoundaryViolation nil #OwnershipError #ok #ok)
"private node refused · slot still nil · slot 2 not lent · a value stored · nil put back"
```

## The way out

Example 30 is the same insertion under the child's *default allocation lease*, without an
allocation plan. Example 2 is the same insertion under an explicit *allocation lease*: the child
allocates the node in the
owner's region, so the reference is one of the slot's own domain and the store passes. Example 3
shows that the insertion survives the child's later failure.
