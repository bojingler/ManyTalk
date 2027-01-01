# Shared collections

*Library reference. For whoever keeps something that several processes read and change. Learn it first:
[8. Transactions](../../learn/08-transactions.md). Another way is an actor: [which one do I take?](which-one.md#keep-what-several-processes-change)*

Four collections whose contents belong to nobody in particular.

```smalltalk
| stock shared |
stock := SharedDictionary new: 32.
stock at: #pen put: 3.
shared := stock reference.
#(1 2 3) parallelDo: [ :i |
    | here |
    here := SharedDictionary on: shared.
    Transaction atomic: [ here at: #pen put: (here at: #pen) + 1 ] ].
stock at: #pen
"=> 6"
```

| | Holds | For |
|---|---|---|
| [`SharedStorage`](#sharedstorage-a-few-places) | a fixed number of places | counters, flags, a few results |
| [`SharedDictionary`](#shareddictionary-values-by-key) | values by key | what many look up and some change |
| [`SharedQueue`](#sharedqueue-one-after-the-other) | elements on their way, up to a limit | one side makes them, the other one uses them |
| [`SharedCache`](#sharedcache-what-can-be-computed-again) | results by key, as long as there is room | what is dear to compute, and can be computed again |

## What holds for all of them

- **They take only what may be shared:** values, classes, actors' references, objects of a `SharedRegion`. An `OrderedCollection` of yours is refused, and nothing
  has changed then:

  ```smalltalk
  (SharedDictionary new: 32) at: #list put: OrderedCollection new
  "=> BoundaryViolation: the value is not admissible for repeated sharing: only values, shared objects and protocol objects may be stored"
  ```

- **The `reference` goes to another process,** not the collection: `SharedDictionary on: aReference` is the same dictionary there. Only what `SharedStorage`
  answers goes along as it is, for it is such a reference.
- **`readOnly` answers a view** that reads and doesn't change. Give it to whoever needs no more. A change through it signals `OwnershipError`. A `SharedQueue` has
  none, for taking an element is a change.
- **Each message is complete by itself.** Nobody sees half a change. But two messages are two: to read and then write, or to change two things, use a
  [transaction](transactions.md).
- You can't make one inside a transaction. Make it before.

## SharedStorage: a few places

`SharedStorage size: 3 initial: 0` has three places, all with a 0. `at:`, `at:put:` and `size` are all it knows: there is no `do:`, and it never grows.

```smalltalk
| seen |
seen := SharedStorage size: 2 initial: 0.
#(3 12 7 25) parallelDo: [ :n |
    | place |
    place := n > 9 ifTrue: [ 2 ] ifFalse: [ 1 ].
    Transaction atomic: [ seen at: place put: (seen at: place) + 1 ] ].
{ seen at: 1. seen at: 2 }
"=> #(2 2)"
```

With `SharedStorage managedSize: 3 initial: 0` you can also lend it, or [a part of it](plans.md#parts-of-a-shared-storage).

## SharedDictionary: values by key

| Message | |
|---|---|
| `new: 32` | 32 is no limit. Say about as many as you expect: with many more it gets slower |
| `at:`, `at:ifAbsent:`, `at:ifPresent:`, `includesKey:`, `size` | as with a [`Dictionary`](collections.md#dictionaries) |
| `at:put:`, `removeKey:`, `removeKey:ifAbsent:` | each a transaction, or a part of yours |
| `at: #pen ifAbsentPut: [ … ]` | the block runs outside the transaction. If somebody else was faster, that value stays, and you get it |
| `do:`, `keysDo:`, `keysAndValuesDo:`, `keys`, `values` | as it was at one moment, in no order. What others change meanwhile isn't seen |
| `collect:`, `select:`, `copy` | answer an ordinary `Dictionary`, which is yours |

If everybody wants the same key all the time, each change makes others begin again. An [actor](actors.md) with a `Dictionary` is better then.

## SharedQueue: one after the other

```smalltalk
| squares shared |
squares := SharedQueue new: 4.
shared := squares reference.
TaskScope run: [ :scope |
    | found var next |
    scope fork: [
        | out |
        out := SharedQueue on: shared.
        1 to: 6 do: [ :n | out nextPut: n * n ].
        out nextPut: #done ].
    found := OrderedCollection new.
    [ (next := squares next) == #done ] whileFalse: [ found add: next ].
    scope join.
    found ]
"=> an OrderedCollection(1 4 9 16 25 36)"
```

| Message | |
|---|---|
| `SharedQueue new: 4` | room for four. Any number of processes may put, and any number may take |
| `new: 4 producers: #one consumers: #one` | the quick form, for **one** process that puts and **one** that takes |
| `nextPut:` | waits while the queue is full |
| `next` | waits while it is empty |
| `nextOrNil`, `peek`, `isEmpty`, `isFull`, `size` | don't wait |

- **Each element goes to one process.** If several take, nobody says which one gets it.
- **Say `#one` only if it is true.** Then the queue is two to four times as fast: it needs no transaction. But nothing checks it, and two that put at the same
  time can lose an element.
- **Nobody tells you that no more will come.** Put a last element that says so, as `#done` above. If the other side ends without it, `next` waits for ever. Once
  everybody waits, `manytalk run` ends with a report: `deadlock: process 1 waiting for an element of a SharedQueue (…)`.
- **Who is cancelled at the queue leaves the element there.** But if `next` has answered it, it is yours, and it goes with you if you are cancelled before you have done
  something with it. So don't cancel a consumer that mustn't lose anything: put an element that tells it to stop, as `#done` above, one for each consumer.
- **Who waits sleeps.** It costs nothing meanwhile, and can be cancelled. Only inside a transaction it asks again and again.
- A transaction can't put in more than there is room for: nobody takes anything out before it has ended.

## SharedCache: what can be computed again

```smalltalk
| sizes shared |
sizes := SharedCache new: 64.
shared := sizes reference.
#(400 500 400 500) parallelCollect: [ :n |
    (SharedCache on: shared) at: n ifAbsentPut: [ n factorial printString size ] ]
"=> #(869 1135 869 1135)"
```

Each number is computed once, or perhaps twice, if two ask at the same moment.

**If there is no end to the keys,** such as the addresses that strangers ask for, or if the program runs for weeks, give the cache a limit. What goes is what was
filled first, and not what was used least:

```smalltalk
| squares |
squares := SharedCache new: 64 keeping: 1000.
1 to: 5000 do: [ :n | squares at: n put: n * n ].
{ squares includesKey: 5000. squares includesKey: 1. squares limit }
"=> #(true false 1000)"
```

| Message | |
|---|---|
| `SharedCache new: 64` | no limit. 64 is the number of parts that it is divided into: say about as many as results |
| `SharedCache new: 64 keeping: 1000` | keeps about 1000 results. Each part keeps its share, here 16 |
| `limit` | 1000, or `nil` without a limit |
| `at: key ifAbsentPut: [ … ]` | looks it up, or computes it and keeps the result |
| `at: key ifAbsent: [ … ]`, `includesKey:` | looks it up |
| `at: key put: value`, `removeKey:`, `flush` | keeps it, drops it, drops all |

- **A result may be lost,** if two processes store something at the same moment. So keep nothing there that you can't compute again. For the rest it is never wrong.
- **Take the limit well above the number of results that you ask for again and again,** twice as many, say. Keys don't spread evenly over the parts. With
  1000 keys in turn and a limit of 1000, some parts are too small for theirs, and about half of the results are computed anew in every round.
- **Without a limit it doesn't forget by itself.** And nothing has an end date, with a limit or without one. `flush` empties it.
- It has no `size`, no `keys` and no `do:`.
- Inside a transaction a new result counts for that transaction at once. Others get it when the transaction has ended, and never if it has failed.

## One for the whole program

If all parts of a program use the same collection, keep its `reference` in a [constant of a class](../language/class-side.md#constants). Then
nobody has to pass it on:

```smalltalk
Class {
	#name : #Visits,
	#superclass : #IdentityObject,
	#classVars : [ 'Counts' ],
	#category : 'Shop'
}
```

```smalltalk method Visits class
initialize
	Counts := (SharedDictionary new: 32) reference
```

```smalltalk method Visits class
count: aPage
	| counts |
	counts := SharedDictionary on: Counts.
	^ Transaction atomic: [ counts at: aPage put: (counts at: aPage ifAbsent: [ 0 ]) + 1 ]
```

```smalltalk
(1 to: 10) parallelDo: [ :i | Visits count: #home ].
Visits count: #home
"=> 11"
```

The dictionary itself can't be the constant: it is yours, as an `OrderedCollection` is, and only what it holds is shared.

A single value that is set once and then read everywhere, such as a setting, needs no collection: declare the variable [`once`](../language/class-side.md#once).

## Errors

| Error | When |
|---|---|
| `BoundaryViolation` | what you store belongs to one process |
| `OwnershipError` | a change through a `readOnly` view |
| `AccessSuspended` | a `SharedStorage`, or this part of it, is [lent](plans.md#parts-of-a-shared-storage) at the moment |
| `KeyNotFound`, `SubscriptOutOfBounds` | as with every collection |
| `TransactionEffectError` | a shared collection was to be made inside a transaction |

**See also:** [Transactions](transactions.md), [Actors](actors.md), [Collections](collections.md#in-several-processes)
