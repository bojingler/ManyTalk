# Parallel collections

*Library reference. Learn it first: [4. Several things at once](../../learn/04-several-things-at-once.md).
Exact rules: [specification §11](../../../spec/foundation_specification.md).*

*This page is a beginning: what isn't here may exist all the same. Not covered yet: `parallelReduceFixed:initial:`.
Choosing for a child at its error: [Answer plans](answer-plans.md).*

One child process for each element, and the results in the order of the elements.

```smalltalk
#(1 2 3 4) parallelCollect: [ :each | each * each ]
"=> #(1 4 9 16)"
```

| Message | Answers |
|---|---|
| `parallelCollect: aBlock` | an Array of the results |
| `parallelDo: aBlock` | the collection itself, when all are done |
| `parallelReduce: aBlock initial: aValue` | one value; the block must be associative, like `+` |
| `parallelSort`, `parallelSort: aBlock` | a sorted Array |
| `parallelCollectTransfer: aBlock` | an Array of objects that the children built and handed over |

The first three have a form with `under:`, which takes a [plan](plans.md).

## What the block takes along

As with a [future](futures.md): values and shared objects. An object of yours has to be lent. This is checked once, before
the first child runs, and for an empty collection too: whether a program fails doesn't depend on its data.

```smalltalk
| rates |
rates := Array with: 2 with: 3.
#() parallelCollect: [ :price | price * (rates at: 1) ]
"=> BoundaryViolation: the callback cannot be invoked: it captures rates (an Array): …"
```

`#(3 1 2) parallelSort` lends the parts by itself.

## What it answers

What the children made may come back even if it can change, unlike the answer of a [future](futures.md). They have all ended, and
nobody else gets their results, so the objects are yours:

```smalltalk
| lists |
lists := #(1 2) parallelCollect: [ :i | OrderedCollection with: i ].
lists first add: 5.
lists first
"=> an OrderedCollection(1 5)"
```

But not an object that a child has made in a region of its own. Answered directly it is refused at once. Inside an Array it comes through, and nobody can use it:

```smalltalk
| direct wrapped |
direct := [ #(1) parallelCollect: [ :i | OwnedRegion create allocateDuring: [ Array with: i ] ] ] on: Error do: [ :error | error class ].
wrapped := #(1) parallelCollect: [ :i | { OwnedRegion create allocateDuring: [ Array with: i ] } ].
{ direct. [ wrapped first first at: 1 ] on: Error do: [ :error | error class ] }
"=> #(CollectionFailure OwnershipError)"
```

The region ended with its child, so this error stays, and it comes where the object is used first, perhaps far from here. Leave the region out, and the object is
yours. Or hand the object over with its region, by `parallelCollectTransfer:` ([below](#objects-that-change-hands)). It is the same with a reduction and with the
result of a task in a [scope](task-scope.md).

## Errors

If a child fails, the others are cancelled, and the operation signals a `CollectionFailure` (`ReductionFailure` for a
reduction). `failures` describes the errors, `positions` says at which elements.

What the other children wrote stays, except inside a transaction.

## Results that everybody shall have

While a [`SharedRegion`](transactions.md#what-can-be-shared) is selected, the children make their objects in it, like you, and the
collection lies there too. So every process can use the result:

```smalltalk
| shared parts |
shared := SharedRegion create.
parts := shared allocateDuring: [ #(1 2 3) parallelCollect: [ :i | Array with: i ] ].
[ (parts at: 1) at: 1 put: #changed ] future value.
parts collect: [ :each | each at: 1 ]
"=> #(#changed 2 3)"
```

Such a child has no place of its own. What it makes can't hold an object that belongs to it alone, nor an ordinary block: that is a
`BoundaryViolation`, also for an Array written as `{ part }`. Where a child needs such things, start it with `under: AllocationRequest
private` and let it select the region for what is to be shared.

## Objects that change hands

With `parallelCollectTransfer:` each child builds an object in a region of its own and hands it over. It is yours from then
on. The Array around them needs a place that can hold them: under a shared region or an allocation lease the operation is
refused with `BoundaryViolation` before any child runs, so select a region of your own around it.

```smalltalk
| shared workspace widgets |
shared := SharedRegion create.
workspace := OwnedRegion create.
widgets := shared allocateDuring: [
    workspace allocateDuring: [
        #(1 2) parallelCollectTransfer: [ :i | TransferResult build: [ Array with: i ] ] ] ].
(widgets at: 1) at: 1 put: #mine.
widgets
"=> #(#(#mine) #(2))"
```

Each object comes with its region. `widgets regionAt: 1` answers it, to you alone, and `(widgets regionAt: 1) unit unseal` opens it, so
that you can allocate more in it or [hand it on](../../understand/ownership.md). Ask the Array that the operation has answered: a copy of it
knows no regions.

## Inside a transaction

`parallelCollect:`, `parallelDo:` and the reductions work inside `Transaction atomic:` too. Each child is a small transaction
of its own: if it succeeds, its changes join yours, and if it fails, they are gone.

```smalltalk
| cells |
cells := SharedStorage size: 3 initial: 0.
{ Transaction atomic: [
    [ #(1 2 3) parallelCollect: [ :i |
        cells at: i put: i * 10.
        i = 3 ifTrue: [ Error signal: 'the third fails' ].
        i ] ]
        on: CollectionFailure
        do: [ :failure | failure return: failure positions ] ].
  cells at: 1. cells at: 2. cells at: 3 }
"=> #(#(3) 10 20 0)"
```

Without the handler the whole transaction is undone, and with it what children 1 and 2 wrote.

- **The outcome is that of the order of the elements.** Later children run ahead, up to 16 positions by default
  (`--speculation-window`; 0 runs one after another). Each is checked when its turn comes, and runs again, unseen, if an
  earlier one changed what it had read.
- **A failure arrives late.** It counts only when all earlier children have ended. Where that could take long, work outside a
  transaction.
- **Loans and allocation leases** hold for the transaction, and come back when the child's turn is over.
- `parallelCollectTransfer:` and task scopes are refused there.

Examples: [a transaction that discards an inserted node](../../understand/programming-model/04-transaction-discards-inserted-node.md),
[a construction undone](../../understand/programming-model/15-transactional-rollback.md),
[why the order in a transaction is no permission](../../understand/programming-model/26-transaction-order-is-not-authority.md),
[a failure that waits for its predecessors](../../understand/programming-model/24-failure-awaits-predecessor.md),
[failures that depend on the schedule](../../understand/programming-model/25-schedule-dependent-failures.md).

**See also:** [Which one do I take?](which-one.md), [TaskScope](task-scope.md), [Plans](plans.md), [Transactions](transactions.md)
