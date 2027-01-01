# Plans: what a child may use

*Library reference. Learn it first: [5. Lending an object](../../learn/05-lending-an-object.md).
Exact rules: [specification §4](../../../spec/foundation_specification.md).*

*This page is a beginning: what isn't here may exist all the same. Not covered yet: parts of
a `SharedStorage`, subregions, lending on what was lent. Answer plans are another thing: they
[choose at an error](exceptions.md#choices-for-another-process).*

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

Ranges are parts of an `Array`. Any other object, an `OrderedCollection` or one of your own classes, is lent with its whole region.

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
pass on (`nondelegable`). The child finds it in its `ChildAuthority`, the argument of its block:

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

Examples with their stories: [1 to 3, 8, 12, 14, 23, 29 and 30](../../understand/programming-model/README.md).

**See also:** [TaskScope](task-scope.md), [Parallel collections](parallel-collections.md),
[Work over a receiver](../../understand/programming-model/work-over-a-receiver.md)
