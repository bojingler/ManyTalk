# Lessons: the curated cases

The cases ManyTalk's programming model is taught with, each reduced to what an application takes
from it. Method sources are shown in `smalltalk` fences (Tonel files hold them); the doits run.

## Work over a receiver

The first thing a Smalltalk programmer types, `[ self compute ] future`, fails for nearly every
receiver: `self` is an identity object its process or actor owns. For `[ balance * rate ] future`
the compiler warns `the block of #future captures self (through balance and rate) …`, and the run
fails with `BoundaryViolation: the block cannot be spawned: it captures self (an Account) …`.
Three forms instead:

```smalltalk
"1. Bind the values first: assign-once temporaries cross by copy."
Account >> interestInBackgroundFor: years
    | amount percent |
    amount := balance.
    percent := rate.
    ^ [ amount * percent * years // 100 ] future

"2. Make the receiver an actor and ask it: (savings request: #interestFor: with: 3) value.
    Inside a turn, a future captures the actor's reference, never self."
Account >> interestFor: years into: aSharedReference
    | me |
    me := Actor current.
    [ aSharedReference at: 1 put: (me request: #interestFor: with: years) value ] future.
    ^ #started

"3. Lend it to structured work: allocated in a region, borrowed by the plan."
Account >> interestsFor: someYears under: aPlan
    ^ someYears parallelCollect: [ :years | self interestFor: years ] under: aPlan
"called as:
    savings := region allocateDuring: [ Account balance: 1000 rate: 5 ].
    savings
        interestsFor: #(1 2 3)
        under: (BorrowRequest readOnly: region control wholeRegionFootprint)"
```

A collection the work needs crosses as values or as a read-only copy, not as the receiver's own
mutable collection. Moving owned storage into an independent future (input transfer) does not
exist yet.

## Blocks are not data; safe callables are templates

An ordinary block carries its creator's activation — receiver, cells, handlers — so no boundary
admits it, whatever it captures and however it is wrapped. `asSafeCallable` converts it once into
an immutable template; children, callbacks and actor messages may carry that. Each invocation
gets fresh private cells from the template: a snapshotted `var` cell is copied per invocation,
the creator's cell is never touched, and two invocations never see each other's assignments. A
callable in a `var` cell is snapshotted when the operation is accepted; a later assignment to the
cell does not reach the children.

State that invocations in several processes share is shared storage, captured as its reference:

```smalltalk run
| shared tally left right |
shared := SharedStorage size: 2 initial: 0.
tally := [ :slot :n | shared at: slot put: n ] asSafeCallable.
left := [ tally value: 1 value: 10 ] future.
right := [ tally value: 2 value: 20 ] future.
left value. right value.
{ shared at: 1. shared at: 2 }
"=> #(10 20)"
```

`shared readOnly` attenuates the capability: a callable over it can read, and a write fails with
`OwnershipError` in whichever process invokes it. Several invocations writing the same cell still
race; the application picks the discipline (one writer, a transaction, an actor).

## Supervision: control against data

`value` delivers the producer's outcome as control: the result, its failure signalled, its
cancellation signalled as `ProducerCancelled`. A supervisor that must go on whatever happened
uses `awaitOutcome`, which answers the outcome as data and never signals:

```smalltalk
outcome := dependency awaitOutcome.
outcome isCancelled
    ifTrue: [ self useFallback ]
    ifFalse: [ outcome isFailed
        ifTrue: [ self recordFailure: outcome failureDescription ]
        ifFalse: [ self useResult: outcome result ] ]
```

So "my dependency was cancelled" is a value it reads, while "I was cancelled" stays control it
does not receive as data: a cancellation of the supervisor ends its wait, runs its `ensure:`
blocks and leaves the producer running. Repeated observation answers the same established
outcome; nothing runs again.

Authority travels only explicitly. The `Future` (`task observation`) may go anywhere and grants
observation alone — `cancel` on it fails, reflection cannot upgrade it. To let another party
cancel, keep the `Task` and hand out `task cancellation`, a capability whose only permission is
cancelling that task; its `cancel` reaches the supervisor as a cancelled outcome.

## Actor wait cycles and the compositions that avoid them

An actor has at most one active turn, and a turn that waits stays active. So a turn that requests
something from its own actor, or a chain of requests that leads back to it, waits for a turn that
can never start. Nothing resolves the cycle behind the program's back; it is shown instead —
`manytalk run` ends with `deadlock: … wait chains: process 1 waits for #quoteThrough: to 'w'
(active, turn 4); actor 'w' (turn 4) waits for #priceStockOf: to 'p' (active, turn 5); actor 'p'
(turn 5) waits for #stock to 'w' (queued behind turn 4) (cycle)`, and the `diagnostics` view
`waitChains` lists the same chain in a live image (`manytalk:diagnostics`). Cancelling the
outermost request ends the waiting turn and lets the queued one run.

**Correlation identifier.** The turn records what it needs under an identifier, hands the work on
with its own reference and returns; a later message brings the answer, and the completion turn
revalidates, since other turns may have run in between:

```smalltalk
Warehouse >> startQuoteFor: aClient using: aPricer
    | id |
    lastQuote := lastQuote + 1.
    id := lastQuote.
    pending at: id put: (Array with: version with: aClient).
    aPricer send: #price:for: with: id with: Actor current.
    ^ id

Pricer >> price: anId for: aWarehouse
    | stock |
    stock := (aWarehouse request: #stock) value.
    aWarehouse send: #quoted:price: with: anId with: stock * 3

Warehouse >> quoted: anId price: aPrice
    | entry |
    (pending includesKey: anId) ifFalse: [ ^ self ].
    entry := pending removeKey: anId.
    (entry at: 1) = version
        ifTrue: [ (entry at: 2) send: #add: with: anId -> aPrice ]
        ifFalse: [ (entry at: 2) send: #add: with: anId -> #stale ]
```

The pricer's `request: #stock` now finds the warehouse idle. **Independent coordinator.** The turn
hands shareable inputs and references to a future, which makes the requests, observes them as
data and reports back by message; it holds none of the actor's state:

```smalltalk
Warehouse >> startCoordinatedQuoteFor: aClient using: aPricer
    | me |
    me := Actor current.
    [ | outcome |
      outcome := (aPricer request: #priceStockOf: with: me) awaitOutcome.
      aClient
          send: #add:
          with: (outcome isSucceeded ifTrue: [ outcome result ] ifFalse: [ #failed ]) ] future.
    ^ #started
```

Keep three things apart: the reply to the initiating request (the identifier, before any price
exists), an acknowledgment that work started, and the later completion message. A reply is the
result of the turn that ran the request; it is never deferred until later work finishes.

## Growing the owner's graph from structured children

A borrow authorizes access to existing storage; allocation is authorized separately.

- **Default lease.** A structured child allocates in the domain its invoker had selected. Select
  the region around the operation (`region allocateDuring: [ TaskScope run: … ]`) and a child
  stores a node it makes into the slot it borrowed; after the join the node is a member of the
  region like any other. Without the selection the node still installs, but in the owner's own
  domain, so `region registerRangeOf:` it fails with `InvalidFootprint`.
- **Private allocation** (`AllocationRequest private`) gives the child a region of its own; its
  objects cannot enter the owner's graph (`BoundaryViolation`, the slot unchanged).
- **Explicit lease** (`AllocationRequest into: region named: #growth`) — another region, a quota
  (`withQuota:`), a lease the child may not hand on (`nondelegable`); the child selects it with
  `(authority allocationNamed: #growth) allocateDuring: [ … ]`.
- **Recursive construction** needs no plan: a builder that collects its children with
  `parallelCollect: [ :childPlan | Builder build: childPlan ]` builds the whole tree in the
  region its caller selected, each level reading its children's nodes once they settle. Pass the
  plan of the tree as a value (children in `asReadOnlyCopy` Arrays).
- **Partitioned initialization.** A builder holding a lease makes an Array, describes disjoint
  ranges of it with `lease temporaryDisjointRangesOf: buffer specifications: #(#(1 4) #(5 4))`
  and lends range *i* to callback *i* with `BorrowRequest exclusiveEach:`.
- Compose a builder's descendant plan with `,` or `CapturePlan build:`, which work under a
  selected lease; a brace Array holding a request from a lease, made inside `allocateDuring:`, is
  refused with a `BoundaryViolation` that says to assemble the plan outside the lease selection.

## Partial progress against rollback

Outside a transaction a failure unwinds control and undoes nothing: what a failed child wrote
stays, its cleanup runs, its borrows return. Inside `Transaction atomic:` each callback is a
closed child transaction: a failed one leaves nothing, and an unhandled failure aborts the whole:

```smalltalk run
| plain inside |
plain := SharedStorage size: 3 initial: 0.
inside := SharedStorage size: 3 initial: 0.
[ #(1 2 3) parallelDo: [ :i |
    plain at: i put: i.
    i = 3 ifTrue: [ Error signal: 'the third fails' ] ] ]
    on: CollectionFailure do: [ :e | e return: nil ].
[ Transaction atomic: [ #(1 2 3) parallelDo: [ :i |
    inside at: i put: i.
    i = 3 ifTrue: [ Error signal: 'the third fails' ] ] ] ]
    on: TransactionFailure do: [ :e | e return: nil ].
{ plain at: 3. inside at: 1. inside at: 2. inside at: 3 }
"=> #(3 0 0 0)"
```

With a `CollectionFailure` handler inside the transaction, the commit publishes what the
successful callbacks wrote and nothing of the failed one. Cleanup is mandatory either way; undo
happens only where a transaction asks for it.

## Failures across an abort

A failure is part of a module's interface. After an abort the handler outside receives a
reconstruction made from what the exception class's escape schema declares; no method of the
exception runs during the export, and nothing of the discarded attempt reaches the handler.

```tonel
"Signalled when an account cannot pay. Its escape schema makes it cross an aborted
Transaction atomic: as itself, with the message and both amounts."
Class {
	#name : #InsufficientFunds,
	#superclass : #Error,
	#instVars : [ 'requested', 'available' ],
	#escapeSchema : { #tag : #InsufficientFunds, #delivery : #typed,
		#fields : { #messageText : #immutableText, #requested : #scalar, #available : #scalar },
		#omitting : { #signalContext : nil } },
	#category : 'Bank'
}

{ #category : #'instance creation' }
InsufficientFunds class >> requested: aNumber available: anotherNumber [
	^ self new setRequested: aNumber available: anotherNumber
]

{ #category : #initialization }
InsufficientFunds >> setRequested: aNumber available: anotherNumber [
	requested := aNumber.
	available := anotherNumber
]

{ #category : #accessing }
InsufficientFunds >> shortfall [
	^ requested - available
]
```

- **Typed** (`#delivery : #typed`): `on: InsufficientFunds do:` runs outside, on a fresh,
  non-resumable instance; its ordinary methods (`shortfall`) work; the abort undid the attempt.
  Field kinds: `#scalar`, `#immutableText`, `#completedValue` (a value, copied whole),
  `#survivingReference` (an object from before the transaction, its contents as restored), and
  others. Every stored field is declared or listed in `#omitting` with its default.
- **Omission** keeps a working object (a buffer, a parse tree) out: inside the transaction a
  handler still reads it; outside the field holds the declared default and no hidden reference.
- **A value that embeds an identity** the attempt allocated — even inside a read-only copy — is
  refused; the delivery falls back to a descriptive `TransactionFailure` with `isOmitted`. Describe
  such data at signal time (`printString`), so the payload is a value all the way down.
- **Descriptive** (`#delivery : #descriptive`, or no schema at all): the handler outside gets a
  `TransactionFailure` with the `tag` and the converted fields in its `description`; handlers of
  the original class do not run. Code recognises a module's failures by its schema: `aFailure
  description schema == (ExceptionEscapeSchema for: PaymentDeclined)`, not by the tag Symbol.

## Failure latency inside transactions

Inside a transaction the callbacks' outcomes are established in input order. A later callback
may run ahead and fail at once, but its failure is established — and its siblings cancelled, the
aggregate delivered — only after every earlier callback's outcome, however long that takes.
Outside a transaction the same failure cancels the siblings at once (and their work is lost). For
independent work that needs an early failure response, run it outside the transaction, or split
long invocations; keep work in the transaction when it must commit together.

## Which failures an aggregate reports depends on the schedule

An aggregate lists its established failures by position, at most 16. Which callbacks reach their
failure before the cancellation from an earlier failure reaches them depends on the schedule, so
the set differs from run to run while the order does not. To check every element, answer
verdicts as data and fail nothing:

```smalltalk run
Transaction atomic: [
    ((1 to: 4) parallelCollect: [ :i |
        (#(2 4) includes: i) ifTrue: [ #invalid ] ifFalse: [ #valid ] ]) asArray ]
"=> #(#valid #invalid #valid #invalid)"
```

## Transaction order is not authority

Inside a transaction an earlier callback is established before a later one, but that order lends
it nothing: under `BorrowRequest exclusiveEach:` callback 1 reading the slot lent to callback 2
meets `OwnershipError`, because both grants are accepted at admission and a grant returns only at
its holder's establishment. When several callbacks need the same slot, say so in the plan:
`BorrowRequest sequential: aFootprint` grants it to each callback in turn, in input order, each
seeing its predecessors' established writes.

## Level 0 changes when, not what

A program run under `--level0=broad` is the same standard Smalltalk: pure sends run ahead while
the method goes on past its stores. When what a speculative segment read turns out stale —
another process wrote it meanwhile — the runtime undoes that segment's stores and runs it again
from its send; a write already published is never repeated or retracted. The answer is one the
program gives without the flag for the same order of the other process's writes; a test that
needs a particular order scripts it, as it would without Level 0.
