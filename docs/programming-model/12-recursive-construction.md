# Example 12 — Recursive graph construction through bounded descendant allocation leases

Spec: §33.6 item 12, §4.22.1–4.22.7, §4.22.11, §11.4. Executable form:
`corpus/Examples-ProgrammingModel/Example12RecursiveConstruction.class.st` (matrix row
E-33.6-12) with the pattern class `TreeBuilder` and the fixtures `ExampleTreePlan` and
`ExampleTreeNode`. Run it with `manytalk test --filter Example12`. Written against ADR-018 C.1–C.5
and F.4.

## The pattern

§4.22.11 requires the corpus to provide a recursive builder. `TreeBuilder class >> build:
allocating:` is it, with §4.22.12.5's local fallback (example 28):

```smalltalk
TreeBuilder class >> build: plan allocating: growth
    ^ growth allocateDuring: [
        | node children |
        node := ExampleTreeNode new.
        node payload: plan payload.
        children := growth remainingRedelegationDepth = 0
            ifTrue: [ plan children collect: [ :childPlan | self buildLocally: childPlan ] ]
            ifFalse: [
                plan children
                    parallelCollect: [ :childPlan :authority |
                        TreeBuilder build: childPlan allocating: (authority allocationNamed: #growth) ]
                    under: (AllocationRequest fromLease: growth named: #growth) ].
        node children: children.
        node ]
```

The specification writes `parallelCollect: [ ... ] allocatingFrom: growth named: #growth`, an
illustrative convenience that establishes one descendant request per callback. The corpus passes
that request as the operation's one `under:` argument: a collection takes an
`AllocationRequest fromLease:` as one lease *per invocation*, each one level less deep than its
source (§4.22.3; ADR-018 B.7). `manytalk lint` rewrites the illustrative form (compatibility row
31).

## The owner chooses the depth

```smalltalk
plan := ExampleTreePlan height: 3 fanOut: 2.                       "15 nodes"
root := TaskScope run: [ :scope |
    | builder |
    builder := scope
        fork: [ :authority | TreeBuilder build: plan allocating: (authority allocationNamed: #growth) ]
        under: (AllocationRequest into: region named: #growth redelegationDepth: plan height).
    scope join.
    builder value ].
```

A positive depth is an explicit owner-authorized policy, never inferred from nesting (§4.22.1).
With the plan's height every builder with children may redelegate — the known-depth policy of
example 27. `ExampleTreePlan` is a value whose children sit in a read-only `Array`
(`asReadOnlyCopy`), so a plan crosses into every callback as an input (§4.22.11 assumes it).

## What each level gets, and gives back

- Every lease has its own fresh storage. Siblings, the issuing builder and the owner are excluded
  from it while it lives (§4.22.5); a builder's lease is never passed to a callback as data — each
  callback selects the lease its own `ChildAuthority` holds.
- Every allocation — nodes, the result collections `parallelCollect:` allocates in the builder's
  selected domain (§11.4), the local loop's Arrays — belongs to the owner's region from allocation
  on. Nothing is copied or relabelled on the way up.
- When a callback settles, its lease returns and its fresh storage consolidates into the issuing
  builder's lease, before the collection answers (§4.22.6–4.22.7). So the builder may read its
  children's nodes: `ExampleTreeNode >> children:` counts the subtree by reading every child node,
  under the builder's consolidated grant.
- Only the outermost return — the owner's child settling at the join — gives the owner the whole
  tree (§4.22.6).

```smalltalk
plan shape = root shape.          "true"
root subtreeSize.                 "15, counted by the builders"
root builders size.               "15: a callback process per node"
(region registerRangeOf: root children from: 1 length: 2) isValid.   "the result Array is the region's"
```

## Why this matters

Recursive construction needs no ownership transfer at any level: destination ownership exists
from allocation on, and authority flows down the lease tree and back up by consolidation. The
depth bounds the delegation edges, not the work: example 13 shows a request beyond it refused,
example 27 the two policies of choosing it, example 28 the local branch.
