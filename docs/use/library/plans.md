# Plans: what a child may use

*Library reference. Learn it first: [5. Lending an object](../../learn/05-lending-an-object.md).
Exact rules: [specification §4](../../../spec/foundation_specification.md).*

*Answer plans are another thing: they [choose at an error](answer-plans.md).*

Every operation that starts a child has a plain form and one with `under:`. The argument is one plan. It says what the child
gets beyond the values that it may take along anyway.

| In the plan | The child | For |
|---|---|---|
| `#(total)` | gets a copy of the `var` temporary `total` | all operations |
| `BorrowRequest readOnly: aFootprint` | may read what the footprint covers | task scopes and parallel collections |
| `BorrowRequest exclusive: aFootprint` | alone may read and write it | the same |
| `BorrowRequest exclusiveEach: footprints` | has the footprint at its position | the same |
| `BorrowRequest sequential: aFootprint` | has it when its turn comes | parallel collections |
| `AllocationRequest private` | makes its objects in a region of its own | task scopes and parallel collections |
| `AllocationRequest into: aRegion named: #name` | may make objects in that region | the same |

Several requests are joined with a comma: `(BorrowRequest exclusive: slot) , (AllocationRequest private)`.

## Copies of temporaries

A temporary that is assigned once goes along without a plan. A `var` temporary is a variable of yours, so the plan has to
name it. The child works on its own copy.

```smalltalk
| var total |
total := 100.
{ ([ total + 1 ] futureUnder: #(total)) value.
  (Task execute: [ total * 2 ] under: #(total)) value.
  ([ :x | total := total + x. total ] asSafeCallableUnder: #(total)) value: 5.
  total }
"=> #(101 200 105 100)"
```

`#(total)` is short for `CapturePlan snapshotting: #(total)`. `CapturePlan build: [ :plan | plan snapshot: #total ]` builds a
plan with a cascade.

`manytalk lint` reports a plan that names something needlessly or wrongly, and `manytalk lint --fix` also rewrites the selectors
of the specification's examples (`futureSnapshotting: #(total)`) into this form.

## Lending

What is lent lies in a region: an `OwnedRegion`, or a `SharedRegion` through its `control`. A `SharedStorage` can be lent as well.
A *footprint* says how much of it:

| Footprint | Covers |
|---|---|
| `region control wholeRegionFootprint` | everything in the region |
| `region registerRangeOf: anArray from: 1 length: 3` | three elements |
| `region registerDisjointRanges: { { anArray. 1. 3 }. { anArray. 4. 3 } }` | several parts that don't overlap |
| `region registerSubregionContaining: { anObject. another }` | [these objects](#some-objects-of-a-region) |
| `FootprintDescriptor unionOf: { aFootprint. another }` | several of these together |

Ranges are parts of an `Array`, and the messages with *register* are there for a `SharedRegion` through its `control`. An `OrderedCollection` is lent with
its whole region.

```smalltalk
| region rates |
region := OwnedRegion create.
rates := region allocateDuring: [ Array with: 2 with: 3 ].
#(10 20 30)
    parallelCollect: [ :price | price * (rates at: 1) ]
    under: (BorrowRequest readOnly: region control wholeRegionFootprint)
"=> #(20 40 60)"
```

While something is lent for writing, your own access to it signals `AccessSuspended`. While it is lent for reading, you may read it
too, and only writing does. A region that is lent as a whole takes no new objects either: lend a range if you go on making some
there. The loan ends with the child, also after an error.

## A part for each child

`exclusiveEach:` gives the first child the first footprint, the second one the second, and so on. So several can fill one list at the same time:

```smalltalk
| region rows halves |
region := OwnedRegion create.
rows := region allocateDuring: [ Array new: 4 withAll: 0 ].
halves := region registerDisjointRanges: { { rows. 1. 2 }. { rows. 3. 2 } }.
#(1 2)
    parallelDo: [ :half |
        rows at: half * 2 - 1 put: half * 10.
        rows at: half * 2 put: half * 10 + 1 ]
    under: (BorrowRequest exclusiveEach: halves).
rows
"=> #(10 11 20 21)"
```

There must be as many footprints as elements, or you get an `InvalidArgument`. One `exclusive:` for all of them is refused, for only one can have it. If each
needs the whole, but one after the other, take `sequential:`. They get it in the order of the list:

```smalltalk
| region sums |
region := OwnedRegion create.
sums := region allocateDuring: [ OrderedCollection with: 0 ].
#(5 3 2)
    parallelDo: [ :n | sums add: sums last + n ]
    under: (BorrowRequest sequential: region control wholeRegionFootprint).
sums
"=> an OrderedCollection(0 5 8 10)"
```

## Some objects of a region

A *subregion* is a few objects of a region that are lent together, while you go on working with the others:

```smalltalk
| region rows part |
region := OwnedRegion create.
rows := region allocateDuring: [ { Array with: 1. Array with: 2 } ].
part := region registerSubregionContaining: { rows first }.
TaskScope run: [ :scope |
    | first |
    first := rows first.
    scope fork: [ first at: 1 put: 10 ] under: (BorrowRequest exclusive: part).
    rows last at: 1 put: 20.
    scope join ].
rows
"=> #(#(10) #(20))"
```

- **Only the objects that you name are lent,** not what they refer to. An `OrderedCollection` keeps its elements in an `Array` of its own, which you don't see. If
  you name only the collection, `add:` in the child signals `OwnershipError`. So this is for an `Array` and for objects of your own classes.
- An object is in one subregion at most.
- A footprint stays registered until `region unregister: part`, and can be lent again and again.

## Parts of a shared storage

A [`SharedStorage`](shared-collections.md#sharedstorage-a-few-places) can be lent too, whole or in parts. For a while it has one
owner then. Make it with `managedSize:initial:`: that answers its `SharedStorageControl`, which may lend it. `readWrite` answers the storage as everybody uses it.

```smalltalk
| control cells halves |
control := SharedStorage managedSize: 4 initial: 0.
cells := control readWrite.
halves := control registerDisjointRanges: #( #(1 2) #(3 2) ).
#(1 2)
    parallelDo: [ :half |
        cells at: half * 2 - 1 put: half.
        cells at: half * 2 put: half ]
    under: (BorrowRequest exclusiveEach: halves).
(1 to: 4) collect: [ :i | cells at: i ]
"=> #(1 1 2 2)"
```

| Footprint | Covers |
|---|---|
| `control footprint` | the whole storage |
| `control registerRangeFrom: 1 length: 2` | two places |
| `control registerDisjointRanges: #( #(1 2) #(3 2) )` | several parts: the first place of each, and how many |

- While a part is lent, nobody else gets at it: that is `AccessSuspended`. `cells awaitAt: 1` waits until it is back.
- **What isn't lent stays open to everybody** who has the storage, the child too. A loan keeps others out of this part. It doesn't keep the child in.

## Lending on

A child may not lend on what it has borrowed, unless the loan says so:

```smalltalk
| region rows half |
region := OwnedRegion create.
rows := region allocateDuring: [ Array new: 4 withAll: 1 ].
half := region registerRangeOf: rows from: 1 length: 2.
TaskScope run: [ :outer |
    outer
        fork: [
            TaskScope run: [ :inner |
                inner fork: [ rows at: 1 put: 9 ] under: (BorrowRequest exclusive: half).
                inner join ].
            rows at: 2 put: 8 ]
        under: (BorrowRequest exclusive: half delegation: #partition).
    outer join ].
rows
"=> #(9 8 1 1)"
```

| `delegation:` | The child may lend on |
|---|---|
| `#none`, and without the word | nothing: `OwnershipError` |
| `#readOnly` | for reading |
| `#partition` | for writing too, as long as the parts don't overlap |

## New objects of a child

A loan allows access to what exists. What a child makes goes where its creator was making objects when the child was started.
So choose your region around the scope, and the child can put a new object into a place that it borrowed:

```smalltalk
| region parent slot |
region := OwnedRegion create.
parent := region allocateDuring: [ Array new: 1 ].
slot := region registerRangeOf: parent from: 1 length: 1.
region allocateDuring: [
    TaskScope run: [ :scope |
        scope
            fork: [ parent at: 1 put: (Array with: #grown) ]
            under: (BorrowRequest exclusive: slot).
        scope join ] ].
parent
"=> #(#(#grown))"
```

Until the child has ended only it reaches the new Array. Then the Array belongs to the region like everything else there. With
`AllocationRequest private` the same store fails with `BoundaryViolation`.

An *allocation lease* gives the child a place of your choice, with a limit if you want one (`withQuota:`), or one that it can't
pass on (`nondelegable`). The child finds it in [its `ChildAuthority`](#what-the-child-has-in-its-hands), the argument of its block:

```smalltalk
| region parent slot |
region := OwnedRegion create.
parent := region allocateDuring: [ Array new: 1 ].
slot := region registerRangeOf: parent from: 1 length: 1.
TaskScope run: [ :scope |
    scope
        fork: [ :authority |
            (authority allocationNamed: #growth) allocateDuring: [
                parent at: 1 put: (Array with: #grown) ] ]
        under: (BorrowRequest exclusive: slot) , (AllocationRequest into: region named: #growth).
    scope join ].
parent
"=> #(#(#grown))"
```

## What the child has in its hands

If the block of a child takes one argument more than it has to, it gets its *child authority*: everything that the plan has given it. For a `fork:` that is the only
argument, for `parallelDo:` the second one. Most blocks don't need it, for what was lent is simply there. It is useful for two things: to use an
allocation lease, as above, and **to give something back early**. Here the child still works, and you have your list again:

```smalltalk
| region rows |
region := OwnedRegion create.
rows := region allocateDuring: [ Array with: 1 with: 2 ].
TaskScope run: [ :scope |
    | child seen |
    child := scope
        fork: [ :authority |
            rows at: 1 put: 10.
            authority leases first return.
            SystemClock sleepMillis: 5000 ]
        under: (BorrowRequest exclusive: region control wholeRegionFootprint).
    SystemClock sleepMillis: 200.
    seen := { rows at: 1. child isSettled }.
    scope cancel.
    scope join.
    seen ]
"=> #(10 false)"
```

| Message | Answers |
|---|---|
| `authority leases` | all that was given: first what is lent, in the order of the plan, then the allocation leases |
| `authority allocationNamed: #growth` | the allocation lease of this name, or `KeyNotFound` |
| `authority allocations` | all allocation leases |
| `aLease return`, `aLease isReturned` | gives it back. From then on the child has no access any more |

It belongs to this child alone, and can't go anywhere. A `readOnly:` loan that all children of a parallel collection have together isn't in it.

## Errors

| Error | When |
|---|---|
| `InvalidFootprint` | a part lies outside or overlaps another, its registration has ended, or it is a range of something else than an `Array`. Or one `exclusive:` was for several children |
| `BorrowConflict` | the same thing is lent already |
| `AccessSuspended` | you, or somebody else, used what is lent. For the objects of a `SharedRegion`, `SharedRegion awaitAccessDuring:` [waits instead](transactions.md#what-can-be-shared) |
| `OwnershipError` | you lend what isn't yours, or the child uses what it has given back |
| `ResourceExhausted` | the `withQuota:` of an allocation lease is used up |
| `BoundaryViolation` | the block takes along an object that the plan doesn't name |

In a child they make the scope or the operation fail: [`ScopeFailure`](task-scope.md#errors), `CollectionFailure`.

Examples with their stories: [1 to 3, 8, 12, 14, 23, 29 and 30](../../understand/programming-model/README.md).

**See also:** [Which one do I take?](which-one.md), [TaskScope](task-scope.md), [Parallel collections](parallel-collections.md),
[Work over a receiver](../../understand/programming-model/work-over-a-receiver.md)
