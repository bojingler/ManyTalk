# 5. A group of tasks

*Learn, for whoever begins with ManyTalk. About ten minutes. You need:
[4. Lending an object](04-lending-an-object.md). Next: [6. When something goes wrong](06-when-something-goes-wrong.md).*

In this step you start processes that belong together: they end together, and if one fails, the others stop.

## Start a group

```smalltalk
TaskScope run: [ :scope |
    | letters words |
    letters := scope fork: [ 'to be or not to be' size ].
    words := scope fork: [ 'to be or not to be' substrings size ].
    scope join.
    { letters value. words value } ]
"=> #(18 6)"
```

A [`TaskScope`](../use/glossary.md#task-scope) is the group. `fork:` starts a process in it, a *child*, and `join` waits
for all of them. `value` answers the result of one child. The last line gives the answer of the whole.

When `run:` answers, no child is still running, whatever happened inside. A `future` may still be.

## One fails, the others stop

```smalltalk
[ TaskScope run: [ :scope |
    scope fork: [ [ true ] whileTrue: [ Processor yield ] ].
    scope fork: [ 1 / 0 ].
    scope join ] ]
        on: ScopeFailure
        do: [ :failure | failure return: failure failures first className ]
"=> #ZeroDivide"
```

The first child would never end: `whileTrue:` repeats its block, and `Processor yield` lets others go first. But the
second child fails, and so the group stops the first. You get one error for the whole, a `ScopeFailure`. Its
`failures` say what went wrong in each child.

## Stop when you have enough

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

`quick value` waits for this child alone. `scope cancel` asks the others to stop, and `join` waits until they have. You
go on with your answer.

## Which one when

| You want | Take |
|---|---|
| one result, some time later | `future` |
| the same work for each element of a list | `parallelCollect:` |
| different pieces of work that belong together | `TaskScope` |

The last two can take a loan along, as in step 4. A `future` can't, because nobody knows when it ends.

## Try it yourself

Start three children that answer 1, 2 and 3, and add up their results. One way:

```smalltalk
TaskScope run: [ :scope |
    | children |
    children := #(1 2 3) collect: [ :n | scope fork: [ n ] ].
    scope join.
    children inject: 0 into: [ :sum :child | sum + child value ] ]
"=> 6"
```

## What you know now

- A group ends as a whole, with a result or with one error.
- `fork:` starts, `join` waits for all, `cancel` stops the rest.

*Look it up: [TaskScope](../use/library/task-scope.md).*
