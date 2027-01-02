# Transactions

*Library reference. Learn it first: [8. Transactions](../../learn/08-transactions.md).
Exact rules: [specification §16 to §20](../../../spec/foundation_specification.md).*

A block whose changes become visible all at once, or not at all.

```smalltalk
| account |
account := SharedStorage size: 2 initial: 0.
Transaction atomic: [
    account at: 1 put: (account at: 1) + 100.
    account at: 2 put: (account at: 2) + 1 ].
{ account at: 1. account at: 2 }
"=> #(100 1)"
```

| Message | What it does |
|---|---|
| `Transaction atomic: aBlock` | runs the block as a transaction and answers its value. Inside another one the block simply belongs to that |
| `Transaction atomicNested: aBlock` | inside another one: a part whose changes can be undone alone |
| `Transaction afterCommit: aBlock` | runs the block once, after the changes have been published; never if they weren't |

If another process changed what the transaction had read, it runs again from its beginning. No error tells you, so nothing may
stand in it that must happen only once.

## Errors

An error that nobody handles inside undoes every change: shared storage, your own objects, and temporaries declared outside.
Only then the handlers outside run. They get a new exception, which can't be resumed.

```smalltalk
| stock |
stock := Dictionary new.
stock at: #bolt put: 3.
[ Transaction atomic: [
    stock at: #bolt put: 0.
    10 / (stock at: #bolt) ] ]
        on: ZeroDivide
        do: [ :e | { e class name. e dividend. stock at: #bolt } ]
"=> #(#ZeroDivide 10 3)"
```

| What left the transaction | What arrives outside |
|---|---|
| an exception whose class [declares how it crosses](../language/classes.md#exceptions-that-cross), as most of ManyTalk's own do | one of the same class, with the declared fields |
| any other error | a `TransactionFailure`; its `tag` names the class |
| a `Warning` or a `Notification` | nothing: it stays inside, unless a handler there passes it on |

If nobody outside handles it either, `atomic:` signals a `TransactionFailure` with it as the cause. The program doesn't go on as if
the changes had been kept. Examples 16 to 19 of the [programming model](../../understand/programming-model/README.md) show each case.

A `^` out of the block publishes the changes, as reaching its end does.

## What is refused inside

Starting a process, sending to an actor, writing a file, using a connection and changing the program can't be undone. They are
refused with `TransactionEffectError` before they happen. Do them afterwards, or in `afterCommit:`. The clock, a file's contents,
the seed of a new `Random` and the value of a future are refused as well, for a transaction can't keep them consistent with what it
reads. Ask for them before the transaction, and use the answer inside. The `Transcript` waits for the end by itself:

```smalltalk
| cell |
cell := SharedStorage size: 1 initial: 0.
Transaction atomic: [
    Transcript show: 'inside, shown at the end'; cr.
    cell at: 1 put: 42.
    Transaction afterCommit: [ Transcript show: 'published '; show: (cell at: 1) printString; cr ] ].
cell at: 1
"=> inside, shown at the end"
"=> published 42"
"=> 42"
```

## A part that may fail

```smalltalk
| ledger audit |
ledger := SharedStorage size: 1 initial: 0.
audit := SharedStorage size: 2 initial: #none.
Transaction atomic: [
    ledger at: 1 put: 100.
    [ Transaction atomicNested: [
        audit at: 1 put: #recorded.
        Error signal: 'the audit fails' ] ]
        on: Error
        do: [ :e | audit at: 2 put: e messageText ] ].
{ ledger at: 1. audit at: 1. audit at: 2 }
"=> #(100 #none 'the audit fails')"
```

The inner part is undone, the rest is published. With a second `atomic:` in its place `#recorded` would have stayed. Outside a
transaction `atomicNested:` is the same as `atomic:`.

For many parts at once see [parallel collections inside a transaction](parallel-collections.md#inside-a-transaction).

## A handler that enters a transaction

If a handler leaves a transaction with `return:`, `retry` or `resume:` of the exception that it handles, what the transaction did
is gone, and no error says so. Let the transaction end first:

```smalltalk
| lost kept answers |
lost := SharedStorage size: 1 initial: #entry.
kept := SharedStorage size: 1 initial: #entry.
answers := {
    [ Error signal: 'busy' ] on: Error do: [ :e |
        Transaction atomic: [ lost at: 1 put: #written. e return: 7 ] ].
    [ Error signal: 'busy' ] on: Error do: [ :e |
        e return: (Transaction atomic: [ kept at: 1 put: #written. 7 ]) ] }.
{ answers. lost at: 1. kept at: 1 }
"=> #(#(7 7) #entry #written)"
```

What `return:` and its like carry must be able to leave the transaction: an older object, a finished value, or a block over such
things, as in `e retryUsing: [ self fallback: mode ]`. The block keeps what a temporary of the `atomic:` block held when the message
was sent. A variable of the handler has the value from before the transaction. For anything else the message signals
`TransactionBoundaryError`, and nothing has been undone.

## What can be shared

| | Holds | |
|---|---|---|
| `SharedStorage size: 2 initial: 0` | a fixed number of places | each access is atomic by itself |
| `SharedDictionary new: 32` | keys and values | each change is a transaction of its own, or part of yours |
| `SharedQueue new: 16` | elements on their way | the same |
| `SharedCache new: 64` | results that can be computed again | a new one waits for the end of the transaction |
| `SharedRegion create` | ordinary objects with their methods | each access to a variable is atomic by itself |

A `SharedStorage` and the objects of a `SharedRegion` go into other processes as they are. A `SharedDictionary` and a `SharedQueue` don't, but their
`reference` does. What each of them can do: [Shared collections](shared-collections.md).

A change that reads and then writes needs a transaction in every case:
`Transaction atomic: [ counts at: #hits put: (counts at: #hits ifAbsent: [ 0 ]) + 1 ]`.

Objects are made in a `SharedRegion` with `allocateDuring:`; an existing one never moves in. An object that belongs to one process
can't be stored there (`BoundaryViolation`). Blocks and exceptions made under `allocateDuring:` stay the process's own: share what an
error says, its `messageText`, not the exception. The children that you start under it make their objects in the region too
([an example](parallel-collections.md#results-that-everybody-shall-have)); a future doesn't.

```smalltalk
| region point workers |
region := SharedRegion create.
point := region allocateDuring: [ Array with: 0 with: 0 ].
workers := (1 to: 4) collect: [ :w |
    [ 1 to: 100 do: [ :i | Transaction atomic: [
        point at: 1 put: (point at: 1) + 1.
        point at: 2 put: (point at: 2) - 1 ] ]. w ] future ].
workers do: [ :each | each value ].
{ point at: 1. point at: 2 }
"=> #(400 -400)"
```

While such an object is [lent](plans.md#lending), whoever else uses it gets `AccessSuspended`. Who would rather wait says so for a stretch of
code. Inside it each access to a variable waits until the loan is back, in whatever method:

```smalltalk
| region point |
region := SharedRegion create.
point := region allocateDuring: [ Array with: 0 with: 0 ].
TaskScope run: [ :scope |
    scope fork: [ point at: 1 put: 3; at: 2 put: 4 ]
        under: (BorrowRequest exclusive: region control wholeRegionFootprint).
    SharedRegion awaitAccessDuring: [ (point at: 1) + (point at: 2) ] ]
"=> 7"
```

The children you fork there wait too, a future doesn't. Accesses to one variable go on in the order in which they began to wait. Nothing becomes atomic by
it: a method that uses two variables may wait before each, so take a transaction as well where they belong together. A process never waits for
its own loan, or for one of the processes that wait for it: that is `AccessSuspended` all the same. And the wait lasts as long as the loan does.

A new object in a region that is lent as a whole has to wait as well, a copy too:

```smalltalk
| region point |
region := SharedRegion create.
point := region allocateDuring: [ Array with: 1 with: 2 ].
TaskScope run: [ :scope |
    scope fork: [ point at: 1 put: 3 ]
        under: (BorrowRequest exclusive: region control wholeRegionFootprint).
    SharedRegion awaitAccessDuring: [ region allocateDuring: [ point shallowCopy ] ] ]
"=> #(3 2)"
```

The copy reads once it may, and is made once the region may grow again. What others write in between isn't in it.

One thing never waits: the description that ManyTalk makes of an error when it leaves its process, or offers a restart. What is lent at that moment
is marked in it as unreadable (`isUnreadable`), and the rest is there. So read what the error has to tell before you signal it, and put
the values into it: that read waits. A handler that reads or prints the lent object waits as well.

The class comments of `Transaction` and `SharedRegion` say the rest.

**See also:** [Which one do I take?](which-one.md), [Shared collections](shared-collections.md), [Actors](actors.md), [Futures](futures.md), [Exceptions](exceptions.md)
