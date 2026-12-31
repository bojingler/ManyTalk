# Common mistakes, the errors they raise, and the fixes

Every refusal below happens before the operation has any effect: no child, no message, no
changed cell. The quoted texts are parts of the messages this release prints; the examples answer
the same under both executors.

## The table

| Mistake | What happens | Fix |
|---|---|---|
| `[ self compute ] future` in a method of an identity class | compile warning; `BoundaryViolation: … it captures self (an Account)` | bind the values to temporaries first; make the class an actor; or lend it to structured work under a borrow (lessons.md) |
| A future, fork or callback captures an owned collection | `BoundaryViolation: … it captures basket (an OrderedCollection): a process-owned object cannot cross the boundary` | capture values or `asArray asReadOnlyCopy`; for structured work lend it with an `under:` plan |
| A block captures a `var` cell | warning; `InvalidCapture: … captures the var cell total without a snapshot` | `under: #(total)`, or bind the value to an assign-once temporary |
| A block captures or sends another block | `BoundaryViolation: … an ordinary block cannot cross the boundary; convert it with asSafeCallable` | `aBlock asSafeCallable` |
| A future answers an object it made | `BoundaryViolation` at `value` | answer a value or a read-only copy (a structured child may answer it) |
| A child captures a `Task`, `ActorControl`, `OwnedRegion` | `BoundaryViolation: … an owner-bound capability … cannot cross the boundary` | pass `task observation`, `task cancellation`, `control reference` |
| A child captures a `SharedQueue`, `SharedDictionary`, `SharedCache` | `BoundaryViolation: … it captures counts (a SharedDictionary)` | pass `queue reference`; rebuild with `SharedQueue on: ref` there |
| Storing an owned object into shared storage, a queue, a dictionary, a shared region | `BoundaryViolation: the value is not admissible for repeated sharing` | store values, shared references, protocol objects |
| Writing through `aReference readOnly` | `OwnershipError` | write through the read-write reference |
| A borrow or allocation request in a future's, task's or safe callable's plan | `InvalidCapture: borrow and allocation requests are accepted only by structured operations` | use `fork:under:` or a parallel collection |
| `exclusiveEach:` with overlapping footprints | `InvalidFootprint: the plan's footprints overlap` | register disjoint ranges (`registerDisjointRanges:`) |
| A second exclusive borrow of a footprint that is still lent | `BorrowConflict` | one plan for both (`exclusiveEach:`, `sequential:`), or after the first child settled |
| The owner touches a lent footprint before the join | `AccessSuspended` (an `OwnershipError`) | `join` first, or read what the child answers |
| A callback writes outside its range, or under `readOnly:` | `OwnershipError: no authority to access the protected contents`, in a `CollectionFailure` | lend what it writes, exclusively |
| A child writes a read-only literal | `ImmutableError` | lend owned storage instead |
| A child stores its private object into the owner's graph | `BoundaryViolation` | drop `AllocationRequest private`; select the region around the operation |
| Two processes update one cell without a transaction | no error: updates are lost | `Transaction atomic: [ … ]` around the read and the write |
| An effect inside a transaction | `TransactionEffectError: … inside a transaction: it could not be undone, so nothing was done; …` | move it after the transaction or into `Transaction afterCommit:` |
| The clock, a file's contents, `Random new` or a future's value inside a transaction | `TransactionEffectError: … is not available inside a transaction, so nothing was done; …` | ask before the transaction and use the answer inside |
| A task scope inside a transaction | `TransactionEffectError: … inside a transaction: there is no task scope there …` | `parallelCollect:` / `parallelDo:`, or the scope outside |
| Expecting a transaction block to run once | the block runs again after a conflict | no external effects inside; `afterCommit:` |
| `on: MyError do:` around an aborted transaction never runs | the handler outside gets a `TransactionFailure` tagged `#MyError` | declare a typed `#escapeSchema` (lessons.md), or handle `TransactionFailure` |
| `resume:` on what arrives from an abort | `TransactionBoundaryError: … cannot be resumed` | `return:`, `retry`, `retryUsing:` |
| A request to the turn's own actor, or a cycle of requests | no error: a deadlock, reported with the wait chains | correlation identifier or coordinator (lessons.md) |
| A reply carrying the actor's own objects | `BoundaryViolation: an actor-owned object cannot cross the boundary` | answer a value or a read-only copy |
| Sending faster than an actor handles | `MailboxFull` | `capacity:`, `admission: #wait`, or fewer messages |
| Sending to a closed actor | `ActorUnavailable`; a queued request fails with `ActorTerminated` | check `isAccepting`, or handle it |
| A one-way failure expected at the sender | nothing at the sender; a report to the reporter (the Transcript) | `request:` when the sender must know |
| `fork:` after `join` | `ScopeStateError` | fork before the join |
| `value` of a failed or cancelled fork | `NoResult` | read `outcome`, or handle `NoResult` |
| A non-associative block in `parallelReduce:initial:` | a wrong, tree-shaped answer | `inject:into:` |
| Reading an aggregate as every failure | its failures depend on the schedule, at most 16 | answer verdicts as data (lessons.md) |
| A consumer waiting on a queue whose producer ended | it polls for ever: `manytalk run` has no step limit without `--reference` | check the producer's `Future` between polls; `close` a `Generator` |
| A live evaluation uses a `Task` or `ActorControl` from an earlier one | `OwnershipError: only the principal of a task may cancel it` | keep `observation`, `cancellation`, `reference`; or one evaluation |

## Refused at the boundary

`self` of an identity object. In a method the compiler warns at build time; the run names the fix:

```smalltalk refused
Compiler evaluate: '[ self size ] future' for: (OrderedCollection with: 1 with: 2)
"=> it captures self (an OrderedCollection)"
"=> bind the values the block needs to temporaries before it"
```

A `var` cell without a snapshot — and the fix, `[ total + 1 ] futureUnder: #(total)`:

```smalltalk refused
| var total |
total := 100.
[ total + 1 ] future value
"=> captures the var cell total without a snapshot"
```

An ordinary block, captured by a child or sent to an actor:

```smalltalk refused
| double |
double := [ :x | x * 2 ].
#(1 2) parallelCollect: [ :each | double value: each ]
"=> an ordinary block cannot cross the boundary; convert it with asSafeCallable"
```

A result the child made, crossing back from an independent future:

```smalltalk refused
[ OrderedCollection new ] future value
"=> a process-owned object cannot cross the boundary"
```

An owner-bound handle — pass `task observation` instead:

```smalltalk refused
| task |
task := Task execute: [ 6 * 7 ].
[ task value ] future value
"=> an owner-bound capability"
```

A facade of shared storage — pass `counts reference` and build `SharedDictionary on:` inside:

```smalltalk refused
| counts |
counts := SharedDictionary new: 8.
[ counts at: #hits put: 1 ] future value
"=> it captures counts (a SharedDictionary)"
```

An owned object stored into a shared cell:

```smalltalk refused
| cell |
cell := SharedStorage size: 1 initial: 0.
cell at: 1 put: OrderedCollection new
"=> the value is not admissible for repeated sharing"
```

## Refused by a plan or a borrow

A callback capturing owned data without a plan; the message offers both fixes:

```smalltalk refused
| rates |
rates := Array with: 2 with: 3.
#(10 20 30) parallelCollect: [ :price | price * (rates at: 1) ]
"=> capture a value instead (a value object, a read-only copy), or lend it with an under: plan"
```

Overlapping footprints in a disjoint plan:

```smalltalk refused
| region parent slot |
region := OwnedRegion create.
parent := region allocateDuring: [ Array new: 2 ].
slot := region registerRangeOf: parent from: 1 length: 1.
#(1 2) parallelDo: [ :i | parent at: 1 put: i ] under: (BorrowRequest exclusiveEach: { slot. slot })
"=> the plan's footprints overlap"
```

The owner's own access while a child holds the borrow, and a second borrow of the same slot (the
child sleeps until it is cancelled: a short one might have ended, and given the slot back, before the
owner's next line):

```smalltalk run
| region parent slot |
region := OwnedRegion create.
parent := region allocateDuring: [ Array new: 1 ].
slot := region registerRangeOf: parent from: 1 length: 1.
TaskScope run: [ :scope | | refused |
    scope
        fork: [ SystemClock sleepMillis: 60000. parent at: 1 put: #first ]
        under: (BorrowRequest exclusive: slot).
    refused := { [ parent at: 1 ] on: AccessSuspended do: [ :e | e return: e class name ].
      [ scope fork: [ parent at: 1 put: #second ] under: (BorrowRequest exclusive: slot) ]
          on: BorrowConflict do: [ :e | e return: e class name ] }.
    scope cancel.
    refused ]
"=> #(#AccessSuspended #BorrowConflict)"
```

## Transactions

```smalltalk refused
Transaction atomic: [ [ 1 + 1 ] future ]
"=> inside a transaction: it could not be undone, so nothing was done"
```

```smalltalk refused
[ Transaction atomic: [ Error signal: 'boom' ] ] on: Error do: [ :e | e resume: 3 ]
"=> cannot be resumed"
```

An exception class without an escape schema of its own — here the kernel's `NetError`, standing
in for one of yours — reaches the outside as a `TransactionFailure`:

```smalltalk run
[ Transaction atomic: [ NetError signal: 'the peer went away' ] ]
    on: TransactionFailure
    do: [ :e | { e tag. e isDescriptive. e description messageText } ]
"=> #(#NetError true 'the peer went away')"
```

## Actors

```smalltalk refused
| log |
log := (Actor spawn: OrderedCollection) reference.
log send: #add: with: 1.
(log request: #asArray) value
"=> an actor-owned object cannot cross the boundary"
```

```smalltalk run
| log closed |
log := (Actor spawn: OrderedCollection with: (ActorSpec build: [ :spec | spec capacity: 2 ]))
    reference.
closed := Actor spawn: OrderedCollection.
closed close.
{ [ 1 to: 10 do: [ :i | log send: #add: with: i ] ]
      on: MailboxFull do: [ :e | e return: e class name ].
  [ closed reference send: #add: with: 1 ]
      on: ActorUnavailable do: [ :e | e return: e class name ] }
"=> #(#MailboxFull #ActorUnavailable)"
```

## Deadlocks

A run in which every process waits ends with exit status 1 and a report; for actor requests it
names the chain (`… waits for #balance to 'savings' (queued behind turn 3) (cycle)`):

```smalltalk refused
(Task execute: [ Checkpoint await: #never ]) value
"=> deadlock: process 1 waiting on a future; process 2 awaiting #never"
```

In a live image the same evaluation runs until its time limit cancels it ("evaluate passed its
limit"); the `diagnostics` views `waitChains` and `processes` show what waits on what
(`manytalk:diagnostics`).
