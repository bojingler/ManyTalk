# Example 43 — Parallel collections while a shared region is selected

Spec: §33.6 item 43, §11.9.9, §4.21.2. Executable form:
`corpus/Examples-ProgrammingModel/Example43CollectionsInASharedRegion.class.st` (matrix row E-33.6-43). Run it with
`manytalk test --filter Example43`.

Both parallel collections answer a collection, and it lies where their invoker would allocate it. What it can hold
depends on that place:

| Selected | `parallelCollect:` | `parallelCollectTransfer:` |
|---|---|---|
| A `SharedRegion` | the collection and what the callbacks make lie in the region, as with `collect:`: every process may use them | `BoundaryViolation`, before a callback runs |
| An `OwnedRegion` inside it | everything is the invoker's | the collection lies there, and each unit becomes the invoker's |

`parallelCollectTransfer:` hands over storage that one process owns alone. An object of a shared region may hold
only what every process may use, so no collection there could hold such a unit. Select a region of your own
around the operation, or take `parallelCollect:` if everybody shall have the objects.
