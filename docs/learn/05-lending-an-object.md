# 5. Lending an object

*Learn, for whoever begins with ManyTalk. About thirty-five minutes. You need:
[4. Several things at once](04-several-things-at-once.md). Next: [6. A group of tasks](06-a-group-of-tasks.md).*

In this step you lend a list to other processes, for reading and for writing. It is the steepest step.

## Lend it for reading

```smalltalk
| region words all |
region := OwnedRegion create.
words := region allocateDuring: [ Array with: 'one' with: 'three' with: 'fifteen' ].
all := region registerRangeOf: words from: 1 length: 3.
#(1 2 3)
    parallelCollect: [ :i | (words at: i) size ]
    under: (BorrowRequest readOnly: all)
"=> #(3 5 7)"
```

Three things are new, one in each line:

- **A place.** Only what lies in a [*region*](../use/glossary.md#region) can be lent. What the block after
  `allocateDuring:` makes lies there, here an `Array`, a list of fixed length.
- **What you lend.** `registerRangeOf:from:length:` names a part: from the first element on, three of them, so all.
- **How.** `under:` takes the conditions. This [`BorrowRequest`](../use/glossary.md#borrow) allows reading.

When all three processes have ended, the loan ends too.

Only an `Array` can be lent in parts. An `OrderedCollection` or your `Account` is lent with its whole region: make it in the
block after `allocateDuring:`, and take `region control wholeRegionFootprint` for `all`.

## Reading is not writing

Now let the block write into the list:

```smalltalk
| region words all |
region := OwnedRegion create.
words := region allocateDuring: [ Array with: 'one' with: 'three' with: 'fifteen' ].
all := region registerRangeOf: words from: 1 length: 3.
#(1 2 3)
    parallelCollect: [ :i | words at: i put: 'x' ]
    under: (BorrowRequest readOnly: all)
"=> CollectionFailure: the parallel collection failed: …"
```

The reason stands in the transcript: `OwnershipError`, for you allowed no writing. It fails on every run.

## Lend each one a part

Several processes may write, each into a part of its own:

```smalltalk
| region squares parts |
region := OwnedRegion create.
squares := region allocateDuring: [ Array new: 6 ].
parts := region registerDisjointRanges: { { squares. 1. 3 }. { squares. 4. 3 } }.
#(1 4)
    parallelDo: [ :first | first to: first + 2 do: [ :i | squares at: i put: i * i ] ]
    under: (BorrowRequest exclusiveEach: parts).
squares
"=> #(1 4 9 16 25 36)"
```

`{ squares. 4. 3 }` means: from the fourth element on, three of them. *Disjoint* parts have nothing in common. Each process
has one for itself, *exclusively*. `1 to: 3 do:` runs its block with 1, 2 and 3.

## Try it yourself

Let three processes fill two elements each.

<details><summary>One way</summary>

Take three parts, `{ squares. 1. 2 }`, `{ squares. 3. 2 }` and `{ squares. 5. 2 }`, then `#(1 3 5)` and `first + 1`.

</details>

## What you know now

- What is to be lent lies in a region. Many may read, or one may write.

*Look it up: [Plans](../use/library/plans.md). Why: [Ownership](../understand/ownership.md).*
