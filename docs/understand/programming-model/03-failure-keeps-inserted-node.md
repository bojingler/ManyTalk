# Example 3 — Why ordinary child failure does not undo an inserted node

Spec: §33.6 item 3, §4.21.8, §5.1, §10.5, §10.7. Executable form:
`corpus/Examples-ProgrammingModel/Example03FailureKeepsInsertedNode.class.st` (matrix row
E-33.6-03). Run it with `manytalk test --filter Example03`.

## Insert, then fail

The child of example 2 inserts its node under its allocation lease and then signals an error:

```smalltalk
failure := TaskScope run: [ :scope |
    scope
        fork: [ :authority |
            [ (authority allocationNamed: #growth) allocateDuring: [
                  parent childAt: 1 put: (ExampleGraphNode payload: #inserted slots: 0) ].
              Error signal: 'the child fails after its insertion' ]
                ensure: [ log at: 2 put: #cleanedUp ] ]
        under: (BorrowRequest exclusive: slot) , (AllocationRequest into: region named: #growth).
    [ scope join. nil ] on: ScopeFailure do: [ :e | e return: e ] ].
```

The scope settles the child — its `ensure:` block runs, its borrow and lease return — and records
a failed outcome; the join delivers it as a `ScopeFailure` whose `failures` hold the child's safe
`FailureDescription` at position 1 (§10.5, §10.7). The owner catches it.

## Nothing is rolled back

```smalltalk
parent payloads.        "#(#parent #inserted)"
```

The inserted node is in the owner's graph. Allocation delegation does not introduce rollback into
ordinary execution (§4.21.8): an exception unwinds control; it does not undo the assignments that
preceded it (§5.1). There is no implicit adoption decision, no success-only publication rule and
no automatic removal of inserted nodes. The graph reflects the ordinary partial progress of the
failed computation, as any sequential program's state reflects the statements that ran before an
exception.

The node is the owner's to keep or to remove — `parent childAt: 1 put: nil` after the join. A
program that wants all-or-nothing growth asks for it: the transactional form of the same
operation rolls the insertion back ([example 4](04-transaction-discards-inserted-node.md), a
closed child transaction of `Transaction atomic:`).

## Why this matters

- Cleanup and authority return are mandatory; undo is not. The scope guarantees that no child
  keeps a lease after the outcome is delivered, not that a failed child left no trace.
- The same holds for cancellation: a child cancelled after its insertion leaves the node too
  (§4.21.8), as Conformance-Allocation's F-34.3-101 checks.
