# TaskScope

*Library reference. Learn it first: [6. A group of tasks](../../learn/06-a-group-of-tasks.md).
Exact rules: [specification §10](../../../spec/foundation_specification.md).*

A group of child processes that cannot outlive the block they were started in.

```smalltalk
TaskScope run: [ :scope |
    | first second |
    first := scope fork: [ 1 + 1 ].
    second := scope fork: [ 2 * 3 ].
    scope join.
    first value + second value ]
"=> 8"
```

## Starting

| Message | Answers | |
|---|---|---|
| `TaskScope run: aBlock` | the value of the block | after every child has ended. The block takes the scope |
| `scope fork: aBlock` | a `ScopedResult` | starts one child |
| `scope fork: aBlock under: aPlan` | a `ScopedResult` | the [plan](plans.md) lends the child an object, or gives it a place to allocate. If the block takes an argument, it gets [what the plan gave it](plans.md#what-the-child-has-in-its-hands) |
| `scope fork: aBlock answering: aPlan` | a `ScopedResult` | an [answer plan](answer-plans.md) chooses at an error |
| `scope forkAll: anArray` | an Array of `ScopedResult` | starts one child for each block, all of them or none |
| `scope forkSupervised: aBlock` | a `ScopedResult` | on an error the child waits for you to [choose a restart](exceptions.md#choices-for-another-process) |

## Waiting and stopping

| Message | What it does |
|---|---|
| `scope join` | waits for all children. Then no more can be started |
| `scope cancel` | asks the unfinished children to stop, and goes on at once |
| `scope nextSettled` | waits for [whichever child ends next](#whichever-comes-first), and answers its `ScopedResult` |
| `result value` | waits for this child alone and answers its result |
| `result state` | `#completed`, `#failed`, `#cancelled` …, without waiting |

## Errors

| Error | When | What to do |
|---|---|---|
| `ScopeFailure` | a child failed, or an error left the block. The other children were cancelled | `failures` describes each child's error. `cause` is the block's own |
| `NoResult` | `value` of a child that failed or was cancelled | ask `isFailed` or `isCancelled` first |
| `ScopeStateError` | `fork:` after `join`, or any use after the block | start the children before `join` |
| `BoundaryViolation` | the block takes along an object that belongs to you | take a value along, or lend the object with `under:` |

```smalltalk
[ TaskScope run: [ :scope |
    scope fork: [ 1 / 0 ].
    scope join ] ]
        on: ScopeFailure
        do: [ :failure | failure return: failure failures first className ]
"=> #ZeroDivide"
```

## The first answer is enough

```smalltalk
TaskScope run: [ :scope |
    | quick slow answer |
    quick := scope fork: [ 6 * 7 ].
    slow := scope fork: [ [ true ] whileTrue: [ Processor yield ] ].
    answer := quick value.
    scope cancel.
    scope join.
    { answer. slow state } ]
"=> #(42 #cancelled)"
```

## Whichever comes first

`quick value` waits for one child that you name. If you don't know which one will be first, ask the scope. It has to know that before the first `fork:`, so
that it keeps what ends meanwhile: `keepSettled`.

```smalltalk
TaskScope run: [ :scope |
    | answers |
    scope keepSettled.
    scope fork: [ SystemClock sleepMillis: 100. 'the long way' ].
    scope fork: [ 'the short way' ].
    answers := OrderedCollection new.
    answers add: scope nextSettled value; add: scope nextSettled value; add: scope nextSettled.
    scope join.
    answers ]
"=> an OrderedCollection('the short way' 'the long way' nil)"
```

`nextSettled` answers each child once, in the order in which they end, and `nil` when there is none left.

**The first that succeeds.** The first to end may be one that failed, and a failure stops the others. So let each child handle its error and answer `nil`, and ask
again until one has something:

```smalltalk
TaskScope run: [ :scope |
    | var child var answer |
    scope keepSettled.
    scope fork: [ [ Error signal: 'the line is dead' ] on: Error do: [ :error | error return: nil ] ].
    scope fork: [ SystemClock sleepMillis: 50. 42 ].
    answer := nil.
    [ (child := scope nextSettled) notNil and: [ (answer := child value) isNil ] ] whileTrue.
    scope cancel.
    scope join.
    answer ]
"=> 42"
```

**Never more than three at once.** With a thousand pieces of work, don't start a thousand children if each takes much memory. Start a new one whenever one has ended:

```smalltalk
TaskScope run: [ :scope |
    | waiting squares var running |
    scope keepSettled.
    waiting := (1 to: 10) asOrderedCollection.
    squares := OrderedCollection new.
    running := 0.
    [ waiting isEmpty and: [ running = 0 ] ] whileFalse: [
        [ running < 3 and: [ waiting notEmpty ] ] whileTrue: [
            | n |
            n := waiting removeFirst.
            scope fork: [ n * n ].
            running := running + 1 ].
        squares add: scope nextSettled value.
        running := running - 1 ].
    scope join.
    squares sorted ]
"=> #(1 4 9 16 25 36 49 64 81 100)"
```

Without `keepSettled`, or with it after the first `fork:`, you get a `ScopeStateError`. What has ended stays in memory until you have asked for it. So ask as often as
you fork.

## Good to know

- A scope can't be used inside a transaction.
- `cancel` doesn't break a child off in the middle: its `ensure:` blocks run first.
- Only the process that opened the scope may use it.
- You may use one child's result and start more children while others still run. `result isSettled` tells without waiting.
- An error that nobody handles in the child is also reported on standard error, or in the transcript of the browser tools.

**See also:** [Which one do I take?](which-one.md), [Futures](futures.md), [Parallel collections](parallel-collections.md), [Plans](plans.md)
