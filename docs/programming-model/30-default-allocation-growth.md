# Example 30 — Graph growth under a structured child's default allocation lease

Spec: §33.6 item 30, §4.3, §4.21.1, §4.21.2, §4.21.5, §4.21.11. Executable form:
`corpus/Examples-ProgrammingModel/Example30DefaultAllocationGrowth.class.st` (matrix row
E-33.6-30) with the fixtures `ExampleGraphNode` and `ExampleFault`. Run it with
`manytalk test --filter Example30` (both executors: add `--parallel`). Written with M4's follow-up
slice A9 (ADR-018 amendment "default allocation leases and redelegation without a depth"), after the
Foundation revision of 2026-10-19.

## The insertion, with the borrow alone

Examples 1 and 2 lend a child one slot of the owner's graph. Here the child stores a node it
allocates itself, and its plan names nothing but the borrow:

```smalltalk
region allocateDuring: [
    TaskScope run: [ :scope |
        scope
            fork: [ parent childAt: 1 put: (ExampleGraphNode payload: #child slots: 1) ]
            under: (BorrowRequest exclusive: slot).
        scope join ] ]
```

The specification writes the same with `fork:snapshotting:borrowing:` (§4.21.11); `manytalk lint`
rewrites that form into the one `under:` plan (compatibility row 31).

## Where the child allocates

Every structured child allocates under its **default allocation lease** (§4.3): fresh storage of
the allocation domain its invoker had selected when the child was accepted. The owner selects its
region around the scope, so the child's node belongs to the owner's region from allocation onward.
Nothing is first created child-owned and adopted later.

That is why the store passes. The slot belongs to the owner's graph, and a store under a borrow is
validated for the domain that owns the target (ADR-018 B.4 step 5); the node is an object of that
very domain. The owner's graph grows by an ordinary assignment.

While the child runs, only it reaches the node — the owner, a sibling, anyone holding a reference
to it fault on its contents (§4.21.5). When the child settles, its default lease ends, its fresh
storage consolidates into the region, and the owner reads the node, writes it under ordinary
ownership and registers a range of it as of any member of its region.

```smalltalk
#(#ok true)    "the node installed · the child had a default lease"
```

## Lending on what the children built

What a child has allocated in the region is a member of it like the owner's own objects (§4.13.2). So
the owner can register the parts of a graph that its children built, and lend each part to another
child:

```smalltalk
nodes := region allocateDuring: [ #(1 2 3 4) parallelCollect: [ :i | Array with: i ] ].
first := nodes at: 1.
left := region registerSubregionContaining: { first. nodes at: 2 }.
right := region registerSubregionContaining: { nodes at: 3. nodes at: 4 }.
TaskScope run: [ :scope |
    scope fork: [ first at: 1 put: #seen ] under: (BorrowRequest exclusive: left).
    scope join ]
```

One registration may name objects of several children and of the owner. While a child still holds the
lease under which one of them was allocated, it is `BorrowConflict` and nothing changes: register after
the join, or after the child's `lease return` (example 2). `ConformanceBuiltPartsTest` shows both.

## The destination follows the selection

The second test leaves out `region allocateDuring:`. The child's default lease then lies in the
domain the owner had selected — its own region. The node still installs: it belongs to the owner's
domain, which the borrowed slot accepts. But it is not a member of the explicit region, so
`region registerRangeOf: installed from: 1 length: 1` is `InvalidFootprint`.

So a builder that wants its children's storage in a particular region selects that region around
the operation, or gives the children an explicit allocation lease into it (example 2).

## What changes the default

- `AllocationRequest private` in the plan gives each child private allocation: its own
  process-owned region, as an independent child has. Its allocations then cannot enter the owner's
  graph — example 1 — and leave the child only through a transfer (§§4.17–4.20, §11.9).
- An explicit `AllocationRequest into: region named: #growth` adds a lease the child selects with
  `allocateDuring:` — for another region of the owner, a quota, or a nondelegable restriction
  (example 2, §4.22.2).
- A child forked while a nondelegable lease is selected allocates privately (§4.21.2).

`AllocationDomain defaultLease` answers the child's default lease, for temporary footprints over its
fresh storage (example 23's kind of work). A child that allocates privately has none, and asking is
`OwnershipError` (§4.21.4); a program that runs in both kinds of children asks inside
`[ ... ] on: OwnershipError do: [ ... ]`. The lease is not the child's to return: that is
`OwnershipError` too (§4.21.9).

The objects the runtime creates for the child's execution — its blocks, the exceptions it creates or
signals — are allocations of its default lease too, so a child may keep blocks and caught exceptions
in the collections it builds there. Another process evaluating such a block after the child ended
gains no authority over the child's mutable cells (§6.8.11): it signals `OwnershipError` before the
body begins (F-34.3-207, `ConformanceDefaultAllocationTest`). A collection that the child builds
under an explicit allocation lease takes no block at all: the store is a `BoundaryViolation`
(§4.21.4).
