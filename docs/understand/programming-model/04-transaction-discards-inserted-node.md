# Example 4 — How the corresponding transactional operation rolls back

Spec: §33.6 item 4, §20.1, §20.3, §20.4, §20.8, §4.21.10, §4.22.9. Executable form:
`corpus/Examples-ProgrammingModel/Example04TransactionDiscardsInsertedNode.class.st` (matrix row
E-33.6-04). Run it with `manytalk test --filter Example04`.

## Example 3's insertion, inside a transaction

[Example 3](03-failure-keeps-inserted-node.md) inserts a node into a slot its owner lent it, then
fails, and the node stays: ordinary failure rolls nothing back (§4.21.8). Here the same insertion
runs inside `Transaction atomic:`, in a transaction-compatible `parallelCollect:` of three
callbacks, each holding one slot of the owner's node and an allocation lease into its region:

```smalltalk
Transaction atomic: [
    (1 to: 3)
        parallelCollect: [ :i :authority |
            Example04TransactionDiscardsInsertedNode
                insert: i into: parent allocating: (authority allocationNamed: #growth) log: log ]
        under: (BorrowRequest exclusiveEach: slots) , (AllocationRequest into: region named: #growth) ]
```

Callbacks 1 and 2 insert `#first` and `#second` and succeed. Callback 3 is example 3's child: it
inserts `#inserted` under its lease, logs it, and signals an error; its `ensure:` block logs its
cleanup:

```smalltalk
[ growth allocateDuring: [ parent childAt: 3 put: (ExampleGraphNode payload: #inserted slots: 0) ].
  log at: 1 put: #inserted.
  Error signal: 'the child fails after its insertion' ]
    ensure: [ log at: 2 put: #cleanedUp. Checkpoint reach: #example04CleanedUp ]
```

The plan is example 3's in the collection's form: `exclusiveEach:` gives slot *i* to callback *i*,
and the allocation request gives every callback a lease of its own. Inside a transaction both are
transaction-local grants, accepted at the operation's admission and returned at each callback's
establishment (ADR-020 H.2, I.6).

## Every callback is a closed child transaction

Inside a transaction a transaction-compatible collection's callbacks are closed child
transactions (§20.1), members of a family the transaction establishes in input order. An
established success merges into the transaction — the slot write, the node, which lies in the
callback's own storage until then — and is published by the outer commit. An established
failure discards the callback's whole contribution (§20.4): the slot write, the log writes, the
cleanup's write, and the node (§4.21.10: "child failure or cancellation discards that child's
allocations and mutations"). The cleanup still runs: it is the child's in-scope unwinding, before
the discard. Only its effects go.

## The failure crosses the transaction

With no handler inside the transaction, the `CollectionFailure` aborts it, and the abort discards
every tentative contribution (§20.8):

```smalltalk
failure := [ Transaction atomic: [ ... ] ] on: TransactionFailure do: [ :e | e return: e ].
failure tag.                     "#CollectionFailure"
parent payloads.                 "#(#parent)"
ExampleFault cells: log.         "#(nil nil)"
```

The siblings' nodes go too: they had merged into the transaction, and the transaction aborted. A
`CollectionFailure` has no escape schema, so it reaches the handler outside as a
`TransactionFailure` tagged with its class name (§19.8).

## The failure is handled in the parent transaction

A handler inside the transaction recovers, and the transaction commits:

```smalltalk
Transaction atomic: [
    [ ... parallelCollect: ... ]
        on: CollectionFailure
        do: [ :failure | failure return: { failure positions asArray. parent payloads } ] ]
"#(#(3) #(#parent #first #second))"
parent payloads.                 "#(#parent #first #second)"
ExampleFault cells: log.         "#(nil nil)"
```

The handler already finds slot 3 empty: callback 3's contribution was discarded when its failure
was established, before the operation delivered the failure (ADR-020 D.4). The commit publishes
the siblings' nodes. Of the failed callback nothing is left, though its cleanup ran — the trace
holds its `#example04CleanedUp` note, a checkpoint arrival, which no rollback removes.

The `on:do:` stands inside the transaction, and that is what keeps the siblings' nodes: its `return:`
ends in the transaction, which goes on. A `return:` whose handler stands outside the transaction, sent
from inside it, abandons it (§18.5).

## The contrast with example 3

| | Example 3, ordinary | Example 4, transactional |
|---|---|---|
| the failed child's node | stays in the owner's graph | gone, with its allocation |
| its log and cleanup writes | stay | gone |
| its cleanup | runs | runs; its effects go |
| its grants | return before the outcome is delivered | return at its establishment, after the discard |
| removing its work | the owner's choice, after the join | the transaction's rule |

Ordinary execution shows partial progress, as any sequential program's state shows the statements
that ran before an exception (§5.1). The transaction is all or nothing per child: a successful
child's work commits with the transaction, a failed child's never becomes visible, whether or not
the parent recovers.

## About the order

The failing callback is the last. An established failure triggers the cancellation of the
unfinished siblings (§20.7); every earlier callback is established before it, and none comes
after it, so there is none to cancel and the outcome is the same in every permitted schedule.
