# Answer plans

*Library reference. For whoever starts work in other processes, and knows already what shall happen if it fails. Learn it first:
[7. When something goes wrong](../../learn/07-when-something-goes-wrong.md). What a restart is: [Exceptions](exceptions.md#restarts).*

Ten thousand lines are read, each in a process of its own, and one of them is no number. Without a plan that one error ends the whole:

```smalltalk
#('12' 'x' '30') parallelCollect: [ :line |
    line asInteger ifNil: [ Error signal: 'no number: ' , line ] ]
"=> CollectionFailure: the parallel collection failed: 1 child failure(s), 0 operation failure(s); in child 2: Error: no number: x"
```

An *answer plan* decides in advance. The work offers a way to go on, and the plan chooses it:

```smalltalk
#('12' 'x' '30')
    parallelCollect: [ :line |
        [ line asInteger ifNil: [ Error signal: 'no number: ' , line ] ]
            withRestart: #useValue
            offering: { #value -> #scalar }
            do: [ :value | value ] ]
    answering: (AnswerPlan on: Error choose: #useValue with: { 0 })
"=> #(12 0 30)"
```

It needs two people, or you twice. Whoever writes the work knows **which ways there are**: `withRestart:offering:do:`. Whoever starts it knows **which one is right
here**: the plan. The same work can run with another plan elsewhere, or with none.

## The work offers

| Write | The plan may choose |
|---|---|
| `[ … ] withRestart: #skip offering: #() do: [ nil ]` | `#skip`, with nothing |
| `[ … ] withRestart: #useValue offering: { #value -> #scalar } do: [ :value \| … ]` | `#useValue` with a number, a character, `true`, `false` or `nil` |
| the same with `#value -> #immutableText` | with a text or a symbol, and not with `nil` |
| the same with `#value -> #(#optional #immutableText)` | with a text, a symbol or `nil` |
| the same with `#value -> #completedValue` | with any value, such as `#(1 2)` |
| `[ … ] withRestart: #skip do: [ nil ]` | nothing: without `offering:` the restart is for handlers in the same process alone |

One error of ManyTalk's own offers something by itself: `ZeroDivide` has `#resume`, with the result to take.

```smalltalk
#(1 0 4) parallelCollect: [ :n | 12 / n ] answering: (AnswerPlan on: ZeroDivide choose: #resume with: { 0 })
"=> #(12 0 3)"
```

## The plan chooses

| Write | It answers |
|---|---|
| `AnswerPlan on: Error choose: #skip with: #()` | errors of this class and of those below it |
| `on: KeyNotFound , ZeroDivide choose: … with: …` | those of several classes |
| `onExactly: Error choose: … with: …` | those of this class alone |
| `onEveryExceptionChoose: … with: …` | everything |
| `on: … choose: … with: … times: 3` | the same, up to three times |
| `firstPlan , secondPlan` | what the first one doesn't |

- **An entry serves once** for each child, unless you say `times:`. The second error of the same child fails as without a plan.
- **The first entry that fits is taken.** So put the special class before the general one.
- A handler inside the work comes first. The plan is only asked for what nobody has handled.

```smalltalk
| twice |
twice := AnswerPlan on: ZeroDivide choose: #resume with: { 0 } times: 2.
#(1 2) parallelCollect: [ :i | 5 / 0 + (i / 0) ] answering: twice
"=> #(0 0)"
```

## Where a plan goes

| The work | With a plan |
|---|---|
| a [future](futures.md), a task | `aBlock futureAnswering: aPlan`, `Task execute: aBlock answering: aPlan` |
| one child of a [task scope](task-scope.md) | `scope fork: aBlock answering: aPlan` |
| the block of the scope itself | `TaskScope run: aBlock answering: aPlan` |
| a [parallel collection](parallel-collections.md) | `parallelCollect: aBlock answering: aPlan`, and so `parallelDo:` and `parallelReduce:initial:` |
| a [transaction](transactions.md) | `Transaction atomic: aBlock answering: aPlan`. What it has done so far stays |
| work that borrows something too | `under: (BorrowRequest …) , aPlan`, with a comma, for [`under:`](plans.md) takes one plan |

```smalltalk
| region rates |
region := OwnedRegion create.
rates := region allocateDuring: [ Array with: 2 with: 0 ].
#(1 2)
    parallelCollect: [ :i | 10 / (rates at: i) ]
    under: (BorrowRequest readOnly: region control wholeRegionFootprint)
        , (AnswerPlan on: ZeroDivide choose: #resume with: { 0 })
"=> #(5 0)"
```

## When it does nothing

A plan that doesn't fit isn't an error. The work fails as if there were none. But the failure of a parallel collection or reduction says why:

```smalltalk
#('12' 'x' '30')
    parallelCollect: [ :line |
        [ line asInteger ifNil: [ Error signal: 'no number' ] ]
            withRestart: #useValue
            offering: { #value -> #scalar }
            do: [ :value | value ] ]
    answering: (AnswerPlan on: Error choose: #value with: { 0 })
"=> CollectionFailure: the parallel collection failed: 1 child failure(s), 0 operation failure(s); in child 2: Error: no number; the answer plan chooses #value, and offered was #useValue"
```

A future, a task and a fork deliver the error itself. There the description tells what was offered: `aFuture awaitOutcome failureDescription`. It can be one of these:

| | |
|---|---|
| The restart has another name, or stands in a part of the work that has ended already | `error restarts` in a handler shows what is on offer |
| The restart was made without `offering:` | say what it takes |
| The plan brings more or fewer arguments than `offering:` names | `{ 0 }` for one, `#()` for none |
| It brings another kind, such as a text for `#scalar` | [the kinds](#the-work-offers) |
| The entry has served already | `times:` |
| The error happened in a child of the child | a plan governs one process. Give that child a plan of its own |

What can't be a plan at all is an error at once:

```smalltalk
AnswerPlan on: 3 choose: #resume with: { 0 }
"=> InvalidArgument: an answer plan selects exception classes, or a set of them"
```

And what the plan brings has to be allowed to cross, as everything that goes to a child:

```smalltalk
[ 1 / 0 ] futureAnswering: (AnswerPlan on: ZeroDivide choose: #resume with: { OrderedCollection new })
"=> BoundaryViolation: the block cannot be spawned: its answer plan chooses resume with an OrderedCollection, which may not enter: …"
```

## If you can't know it in advance

Then let the child wait and ask you, or somebody at the screen: a [supervised child](exceptions.md#choices-for-another-process). Nobody has to wait with a plan, and it is the
same each time. So take the plan where you can.

**See also:** [Example 32](../../understand/programming-model/32-planned-callbacks.md), a plan for callbacks, and
[example 34](../../understand/programming-model/34-plan-at-an-abort-boundary.md), one that keeps a transaction;
[Errors and restarts](../../understand/errors-and-restarts.md), which says why there are restarts
