# Example 39 — The wrapped private result

Spec: §33.6 item 39 and "The wrapped private result", §4.21.5, §7.5, §11.4. Executable form:
`corpus/Examples-ProgrammingModel/Example39WrappedPrivateResult.class.st` (matrix row E-33.6-39)
with the fixtures `ExampleGraphNode` and `ExampleFault`. Run it with
`manytalk test --filter Example39`.

> Result validation examines the reference that a child returns. It does not examine what that
> reference reaches. Wrapping a rejected result does not make it deliverable. It makes the rejection
> late.

## The same mistake, answered twice

Both callbacks build their node in a region that they create themselves, so the node is storage
that the callback owns privately:

```smalltalk
direct := items parallelCollect: [ :item | | region |
    region := OwnedRegion create.
    region allocateDuring: [ ExampleGraphNode payload: item ] ].

wrapped := items parallelCollect: [ :item | | region node |
    region := OwnedRegion create.
    node := region allocateDuring: [ ExampleGraphNode payload: item ].
    { node } ].
```

| | `direct` | `wrapped` |
|---|---|---|
| The callback returns | a reference to storage that it owns privately | an array from its default allocation lease, which holds such a reference |
| Result validation | refuses it: `BoundaryViolation` | admits the array and does not look inside |
| The operation | cancels the other callbacks and signals `CollectionFailure`, which names each callback that failed, by its position | succeeds |
| Use of a node | none is delivered | `==` and `isNil` answer; `wrapped first first payload` signals `OwnershipError` |
| Recovery | repair the callback the failure names | none: the region ended with its callback |

Nothing unsafe happens in the second form. The invoker gains no access to the callback's storage.
What it loses is the early report: the error arrives in other code, at the first access to a node.

This follows from two rules. The fresh storage of a default allocation lease is the callback's
working heap, where it may keep references to its own regions, so the store into the array is not
examined. And a result's passage examines one reference, not the graph behind it.

## What to write instead

| The result is meant to | Form |
|---|---|
| belong to the invoker | create no region: `{ ExampleGraphNode payload: item }` lies under the default allocation lease and is the invoker's (example 30), or allocate under an explicit lease (example 2) |
| be a unit of its own | `parallelCollectTransfer:` with `TransferResult build: [ … ]`; every member of the unit is examined, so a mistake inside it is reported at the operation |
| carry data only | answer a completed value |

## How to recognize it

The sign is an `OwnershipError` that is not an `AccessSuspended`, in the invoker, on an object that
was reached through a settled child's result. `AccessSuspended` refines `OwnershipError`, so a
handler of the second receives both:

| The access signals | Cause | Trying again |
|---|---|---|
| `AccessSuspended` | the invoker has authority, and a live grant suspends it, for example because a sibling still borrows the storage | succeeds once the grant has returned |
| `OwnershipError`, storage the child owned privately | the wrapped private result | cannot succeed |
| `OwnershipError`, storage of another owner that is alive | the child passed on a reference that was not its own | succeeds only after a transfer to the invoker |

## Where else

The lateness belongs to the passage of a child's result, not to collections. The second test shows
it for the value of a fork in a `TaskScope`. The operands and the answer of `parallelReduceFixed:initial:`
and `parallelReduce:initial:` pass in the same way.
