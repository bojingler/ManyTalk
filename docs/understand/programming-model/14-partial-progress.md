# Example 14 — Ordinary recursive-construction failure preserving partial progress

Spec: §33.6 item 14, §4.22.8, §4.21.8, §4.23.1–4.23.5, §11.6. Executable form:
`corpus/Examples-ProgrammingModel/Example14PartialProgress.class.st` (matrix row E-33.6-14).
Run it with `manytalk test --filter Example14`.

## Install as you go

`TreeBuilder` (example 12) assembles each node's children from its collection's results, so a
failed callback leaves nothing behind but unreachable fresh objects. This example builds a tree
that *installs* every node as soon as it exists, so a failure shows what the construction
achieved:

- The owner lends its root builder slot 1 of a holder node and a root lease:
  `(BorrowRequest exclusive: slot) , (AllocationRequest into: region named: #growth)`.
- The root builder allocates the root node under its lease and installs it into the lent slot at
  once. Then it describes each child slot of its own fresh root node as a temporary footprint
  (§4.23: no redelegation is needed to initialize an object the builder created) and lends slot
  *i* to callback *i*, together with a descendant lease — one plan, composed while it allocates:

```smalltalk
slots := growth temporaryDisjointRangesOf: node specifications: { #(1 1). #(2 1). #(3 1) }.
growth allocateDuring: [
    (1 to: 3)
        parallelDo: [ :i :authority |
            Example14PartialProgress
                install: (plan children at: i) into: node at: i
                allocating: (authority allocationNamed: #growth) done: done ]
        under: (BorrowRequest exclusiveEach: slots) , (AllocationRequest fromLease: growth named: #growth) ]
```

  Plans are made in the process's default allocation domain whatever is selected, so the
  composition works under the lease (the integrator's decision on WS-F3.6's question 3; a brace
  Array of requests allocated under the lease would be refused, with a `BoundaryViolation` that
  says to assemble the plan outside the lease selection).
- Each callback installs its node into its slot, then its own children one by one, locally,
  under its lease.

## One builder fails

The builder of `#b` installs `#b` and its first child `#b1`, then signals an error. The collection
settles every callback and delivers a `CollectionFailure` naming input position 2 (§11.6), which
the root builder catches like any exception:

```smalltalk
[ self buildChildrenOf: node plan: plan allocating: growth ]
    on: CollectionFailure
    do: [ :failure | log at: 1 put: failure positions. failure return: node ]   "#(2)"
```

Every lease returns and consolidates — the failed builder's included (§4.22.8: its surviving
destination-owned allocations still undergo mandatory authority consolidation) — and after the
outermost return the owner finds every node that was installed:

```smalltalk
holder payloads.           "#(#holder #root #a #b #b1 #c)"
```

The successful builders' nodes, and the failed builder's own: `#b` with `#b1`, without `#b2` and
`#b3`. Failure rolls nothing back; unreachable allocations are reclaimed as usual. Inside a
transaction a failed builder's subtree is discarded with it instead
([example 15](15-transactional-rollback.md)).

## About the wait

The failing builder waits until its siblings have installed their nodes before it fails. A
failure requests cancellation of the unfinished siblings (§11.6): without the wait, a sibling the
schedule had not started yet would settle cancelled without installing anything, and the example
would show a different — equally ordinary — partial progress on some schedules. The wait makes
the example's outcome the same under every seed and both executors.
