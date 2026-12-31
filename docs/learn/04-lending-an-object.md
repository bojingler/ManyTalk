# 4. Lending an object

*Learn, for whoever begins with ManyTalk. About ten minutes. You need:
[3. Several things at once](03-several-things-at-once.md). Next: [5. A group of tasks](05-a-group-of-tasks.md).*

In step 3 ManyTalk refused to let another process use your list. In this step you lend it, first for reading, then for
writing.

## Lend it for reading

```smalltalk
| region words |
region := OwnedRegion create.
words := region allocateDuring: [ OrderedCollection new ].
words add: 'one'; add: 'three'; add: 'fifteen'.
#(1 2 3)
    parallelCollect: [ :i | (words at: i) size ]
    under: (BorrowRequest readOnly: region control wholeRegionFootprint)
"=> #(3 5 7)"
```

Two things are new:

- **A place.** Only what lies in a [*region*](../use/glossary.md#region) can be lent. What the block after
  `allocateDuring:` makes lies there. It is still yours, and you use it as before.
- **The conditions,** after `under:`. This [`BorrowRequest`](../use/glossary.md#borrow) says that the processes may
  read, and `wholeRegionFootprint` that they may read everything in the region.

When all three have ended, the loan ends too.

## Reading is not writing

Now let the block write. The operation fails with a `CollectionFailure`, and you ask that for the reason:

```smalltalk
| region words |
region := OwnedRegion create.
words := region allocateDuring: [ OrderedCollection new ].
words add: 'one'; add: 'three'; add: 'fifteen'.
[ #(1 2 3)
    parallelCollect: [ :i | words at: i put: 'x' ]
    under: (BorrowRequest readOnly: region control wholeRegionFootprint) ]
        on: CollectionFailure
        do: [ :failure | failure return: failure failures first className ]
"=> #OwnershipError"
```

It fails on every run, not only when two processes happen to meet.

## Lend each one a part

Several processes may write if each has a part of its own. An `Array` is a list of fixed length. Two processes fill one
half each:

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

`{ squares. 4. 3 }` means: from the fourth element on, three of them. The first process gets the first part, the second
process the second. Nothing was copied: they wrote into your own `squares`.

## Try it yourself

Let three processes fill two elements each. *(One way: three parts, `{ squares. 1. 2 }`, `{ squares. 3. 2 }` and
`{ squares. 5. 2 }`; then `#(1 3 5)` and `first + 1`.)*

## What you know now

- What is to be lent lies in a region.
- Many may read, or one may write. Parts can be lent one by one.
- When the work ends, the loan ends.

*Look it up: [Plans](../use/library/plans.md). Why it is so: [What is different](../understand/what-is-different.md).*
