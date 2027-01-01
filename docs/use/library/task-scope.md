# TaskScope

*Library reference. Learn it first: [6. A group of tasks](../../learn/06-a-group-of-tasks.md).
Exact rules: [specification §10](../../../spec/foundation_specification.md).*

*This page is a beginning: what isn't here may exist all the same. Not covered yet: what a
child finds in its `ChildAuthority`. Choosing for a child at its error: [Exceptions](exceptions.md#choices-for-another-process).*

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
| `scope fork: aBlock under: aPlan` | a `ScopedResult` | the plan lends the child an object, or gives it a place to allocate |
| `scope forkAll: anArray` | an Array of `ScopedResult` | starts one child for each block, all of them or none |
| `scope forkSupervised: aBlock` | a `ScopedResult` | on an error the child waits for you to choose a restart |

## Waiting and stopping

| Message | What it does |
|---|---|
| `scope join` | waits for all children. Then no more can be started |
| `scope cancel` | asks the unfinished children to stop, and goes on at once |
| `scope nextSettled` | waits for whichever child ends next, and answers its `ScopedResult`; `nil` when none is left. Send `scope keepSettled` before the first `fork:` |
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

## Good to know

- A scope can't be used inside a transaction.
- `cancel` doesn't break a child off in the middle: its `ensure:` blocks run first.
- Only the process that opened the scope may use it.
- You may use one child's result and start more children while others still run. `result isSettled` tells without waiting.
- An error that nobody handles in the child is also reported on standard error, or in the transcript of the browser tools.

**See also:** [Futures](futures.md), [Parallel collections](parallel-collections.md), [Plans](plans.md)
