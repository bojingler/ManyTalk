# Example 12 — Recursive graph construction through descendant allocation leases

Spec: §33.6 item 12, §4.3, §4.22.1–4.22.7, §4.22.11, §11.4. Executable form:
`corpus/Examples-ProgrammingModel/Example12RecursiveConstruction.class.st` (matrix rows
E-33.6-12 and R-4.22.11-02) with the pattern class `TreeBuilder` and the fixtures `ExampleTreePlan`
and `ExampleTreeNode`. Run it with `manytalk test --filter Example12`. Written against ADR-018
C.1–C.4 and F.4, revised for the default allocation leases of slice A9 (the Foundation revision of
2026-10-19).

## The pattern

§4.22.11 requires the corpus to provide a recursive builder. `TreeBuilder class >> build:` is it,
and it writes no allocation plan:

```smalltalk
TreeBuilder class >> build: plan
    | node |
    node := ExampleTreeNode new.
    node payload: plan payload.
    node children: (plan children parallelCollect: [ :childPlan | TreeBuilder build: childPlan ]).
    ^ node
```

Every callback of the collection is a structured child, and every structured child allocates
under its default allocation lease: fresh storage of the allocation domain its invoker had selected
when the collection was accepted (§4.3). For the top builder's callbacks that is the owner's
selection; for every callback below, the default lease of the builder that invoked it — the
callbacks' leases are its descendants (§4.22.1). No depth limits the recursion: it is bounded by the
structured lifetimes, each lease ending before its invoker's.

## The owner chooses the destination

```smalltalk
plan := ExampleTreePlan height: 3 fanOut: 2.                       "15 nodes"
root := region allocateDuring: [
    TaskScope run: [ :scope |
        | builder |
        builder := scope fork: [ TreeBuilder build: plan ].
        scope join.
        builder value ] ].
```

The owner selects the region around the scope, so the builder's default lease — and with it the
whole tree — lies in the region. `ExampleTreePlan` is a value whose children sit in a read-only
`Array` (`asReadOnlyCopy`), so a plan crosses into every callback as an input (§4.22.11 assumes
it).

## What each level gets, and gives back

- Every lease has its own fresh storage. Siblings, the invoking builder and the owner are excluded
  from it while it lives (§4.22.5).
- Every allocation — nodes, the result collections `parallelCollect:` allocates in the builder's
  default domain (§11.4) — belongs to the owner's region from allocation on. Nothing is copied or
  relabelled on the way up.
- When a callback settles, its default lease ends and its fresh storage consolidates into the
  invoking builder's, before the collection answers (§4.22.6–4.22.7). So the builder may read its
  children's nodes: `ExampleTreeNode >> children:` counts the subtree by reading every child node.
- The owner's join gives it the whole tree.

```smalltalk
plan shape = root shape.          "true"
root subtreeSize.                 "15, counted by the builders"
root builders size.               "15: a callback process per node"
(region registerRangeOf: root children from: 1 length: 2) isValid.   "the result Array is the region's"
```

## The same tree through explicit leases

§4.22.11 also asks for the construction into another region of the owner through an explicit root
lease and explicit descendant requests. `TreeBuilder class >> build:allocating:` is that form:

```smalltalk
TreeBuilder class >> build: plan allocating: growth
    ^ growth allocateDuring: [
        | node children |
        node := ExampleTreeNode new.
        node payload: plan payload.
        children := plan children
            parallelCollect: [ :childPlan :authority |
                TreeBuilder build: childPlan allocating: (authority allocationNamed: #growth) ]
            under: (AllocationRequest fromLease: growth named: #growth).
        node children: children.
        node ]
```

The owner forks the builder under `AllocationRequest into: region named: #growth`; each callback
selects the lease its own `ChildAuthority` holds, never its builder's lease passed as data. The
specification writes `parallelCollect: [ ... ] allocatingFrom: growth named: #growth`; the corpus
passes the descendant request as the operation's one `under:` argument, one lease per invocation
(ADR-018 B.7; `manytalk lint` rewrites the illustrative form, compatibility row 31). The second
test checks the same tree, and that every explicit lease has returned.

## Why this matters

Recursive construction needs no ownership transfer at any level and, under the default leases, no
allocation plan: destination ownership exists from allocation on, and authority flows down the
lease tree and back up by consolidation. Example 14 shows an ordinary failure keeping what the
builders installed; [example 15](15-transactional-rollback.md) the transactional rollback of the
same construction, under default leases and into another region through explicit leases.
