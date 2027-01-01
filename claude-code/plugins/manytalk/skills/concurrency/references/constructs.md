# The constructs and their protocols

Each section lists what an application uses; the examples answer the same under both executors.
Every operation that starts work elsewhere has a plain form and one `under:` form taking
one plan (Capture plans, below); an answer plan and supervision have short forms of their own beside it
(Answer plans and supervised children, below).

## Futures

`aBlock future` (`futureUnder: aPlan`) starts an independent child and answers its `Future`, the
observation handle: repeatedly shareable, so any process may wait on it.

- `value` (also `join`, `result`) waits and answers the result, or signals the failure again on
  every call. A failure arrives as a fresh, non-resumable instance of its own class when the class
  declares a typed escape schema (most kernel exceptions do; Transactions, below), otherwise as
  `IndependentFailure` whose `description tag` names the class. A cancelled producer signals
  `ProducerCancelled`, an ordinary `Error` of the observer that it may handle.
- `exception` answers the failure without signalling it; `awaitOutcome` answers an `Outcome`.
- `state` is `#pending`, `#completed`, `#failed` or `#cancelled`; `isPending`, `isCompleted`,
  `isFailed`, `isCancelled` tell without waiting.
- A wait is a cancellation point of the observer: cancelling the observer ends its wait and leaves
  the producer running.
- The result must cross back: values, shared and protocol objects. A fresh owned object fails the
  future with `BoundaryViolation`.

`Outcome`: `isSucceeded` (`isCompleted`), `isFailed`, `isCancelled`, `result` (`value`),
`failureDescription`, `cancellationDescription`. Reading it never signals (the supervisor's form is
in [lessons.md](lessons.md)).

## Tasks and cancellation

`Task execute: aBlock` (`execute:under:`; `execute:on: #default` or `#secondary` for the pool,
`execute:on:under:`) answers the `Task`, the control handle. It is owner-bound: only the process
that created it may use it, and it crosses no boundary.

- `observation` answers the task's `Future` — hand that to others.
- `cancel` requests cancellation; the child accepts it at its next cancellation point (a wait, a
  join, a VM safe point), runs its `ensure:` blocks and ends cancelled.
- `cancellation` issues a `CancellationCapability`: whoever holds it may `cancel` that one task
  and learn `isActive` — nothing else. Pass it to delegate cancellation.
- `value`, `join`, `exception`, `awaitOutcome` forward to the observation.
- `priority` / `priority:` — the band 0 (low), 1 (normal) or 2 (high); every band keeps being
  served, a higher one only gets lower latency.

Sharing the observation handle shares the result, never control:

```smalltalk run
| producer watcher |
producer := Task execute: [ 6 * 7 ].
watcher := [ :result | [ result value + 1 ] future ] value: producer observation.
watcher value
"=> 43"
```

## Generators

`Generator on: [ :yielder | … yielder yield: x … ]` (`on:under:`) runs the producer in a process
of its own once the first element is asked for; it runs ahead by at most `capacity:` elements
(16 by default) and may be infinite. The consumer side is `do:` and the iteration protocol, `next`,
`atEnd`, `peek`, lazy `collect:` and `select:`, and `close`, which cancels the producer. Elements
must be shareable; close a generator you stop reading.

## Task scopes

`TaskScope run: [ :scope | … ]` evaluates the block with a scope the current process owns and
answers the block's value once every child has settled.

- `fork: aBlock` (`fork:under:`) admits one child and answers its `ScopedResult`; a refused fork
  is no child and the earlier ones run on. `forkAll: anArrayOfBlocks` (`forkAll:under:`) admits
  all or none and answers an Array of results. A fork block takes no argument or one, its
  `ChildAuthority`.
- `ScopedResult`: `value` waits for that fork alone, then answers its result or signals `NoResult`
  (`isFailed`, `isCancelled`, `failureDescription`); `outcome` answers the `Outcome`; `state` and
  `isSettled` tell without waiting. The owner may use one result and fork more while siblings run.
- `join` closes the scope, waits for every child and delivers failure over cancellation over
  success: a `ScopeFailure`, or cancellation. A later `fork:` signals `ScopeStateError`.
- A failing child, a failure of the body or a cancellation of the owner cancels the unfinished
  children. An `Error` escaping the body becomes a `ScopeFailure`: `bodyFailure` describes that error, and
  `cause` is the exception itself, where its storage may still be read.
- `cancel` stops the children the owner no longer needs, and the owner goes on: it waits for
  nothing, and the join (or the end of the body) then waits for their cleanup and returns. A
  completed child keeps its result, a cancelled one's `value` is `NoResult`. A child whose
  cleanup fails still fails the scope, and a cancellation of the owner itself still ends it.
- `nextSettled` answers the `ScopedResult` of whichever child settles next, each child once, in the order
  in which they settled, and nil when none is left; it waits if it has to. The owner sends `keepSettled`
  before the first fork; without it `nextSettled` signals `ScopeStateError`. The first to settle may have
  failed: its `value` is `NoResult`.
- A `fork:` into an open scope that is cancelled already, by a failure or by `cancel`, is
  accepted, and its body does not begin. `isCancelled` tells; `recordedOutcome` answers
  `#successful`, `#failed`, `#cancelled` or `#cancelledByOwner` once the scope has settled.
- Children run in the owner's band and pool and start with the owner's dynamic bindings that may
  cross. A scope is refused inside a transaction.

```smalltalk run
TaskScope run: [ :scope |
    | results |
    results := scope forkAll: { [ 1 + 1 ]. [ 2 * 3 ]. [ 10 - 1 ] }.
    scope join.
    results collect: [ :each | each value ] ]
"=> #(2 6 9)"
```

The first result, whichever child has it, and the rest stopped:

```smalltalk run
TaskScope run: [ :scope |
    | slow answer |
    scope keepSettled.
    slow := scope fork: [ [ true ] whileTrue: [ Processor yield ] ].
    scope fork: [ 6 * 7 ].
    answer := scope nextSettled value.
    scope cancel.
    scope join.
    { answer. slow state. scope recordedOutcome } ]
"=> #(42 #cancelled #cancelledByOwner)"
```

## Parallel collections and reductions

On any collection (a non-Array is first copied in its `do:` order), each with an `under:` form:

| Selector | Answers |
|---|---|
| `parallelCollect: aBlock` | an Array of the results in input order |
| `parallelDo: aBlock` | the receiver, once every callback succeeded |
| `parallelReduce: aBlock initial: x` | the reduction; `aBlock` must be associative |
| `parallelReduceFixed: aBlock initial: x` | the reduction over a fixed tree: `x` and the elements paired left to right, independent of the worker count |
| `parallelCollectTransfer: aBlock` | each callback answers a transfer result; refused in a transaction |
| `parallelSort`, `parallelSort: aSortBlock` | a new sorted Array (stable); elements must be shareable |

Every callback is a logical process of its own; a callback block may take one more argument, its
`ChildAuthority`; a `^` inside it fails that callback (`CannotReturn`). The captures are checked
once, before any callback runs. A callback may answer a fresh object it made: it belongs to the
invoker. There is no parallel fold: a sequential recurrence is `inject:into:`, and a
non-associative block gives a tree-shaped answer:

```smalltalk run
{ #(1 2 3 4 5) inject: 0 into: [ :a :b | a - b ].
  #(1 2 3 4 5) parallelReduceFixed: [ :a :b | a - b ] initial: 0.
  (1 to: 100) parallelReduce: [ :a :b | a + b ] initial: 0 }
"=> #(-15 1 5050)"
```

A failure arrives as a `CollectionFailure` (`ReductionFailure` for reductions; a scope's is a
`ScopeFailure`), all three `StructuredFailure`s: `failures` (safe `FailureDescription`s, never the
exception objects; at most 16 kept), `positions` (1-based, parallel to `failures`), `omitted`,
`truncated`, `operationFailures`, `cancellation`; a `ScopeFailure` has `bodyFailure` too, nil unless the body failed.
The first established failure cancels the unfinished callbacks.

## Capture plans

What enters a child beyond its immutable bindings travels in the operation's one `under:` plan.

| Standard form | Shortcut |
|---|---|
| `aBlock futureUnder: (CapturePlan snapshotting: #(total))` | `aBlock futureUnder: #(total)` |
| `CapturePlan build: [ :plan \| plan snapshot: #total; readOnly: aFootprint ]` | `#(total) asCapturePlan , (BorrowRequest readOnly: aFootprint)` |

An array literal of Symbols in the `under:` position is compiled to the plan once. `,` composes
(start from a plan or a request, since an Array's own `,` concatenates Arrays). A snapshot reads
the `var` cell once, when the operation is accepted; the child works on a private copy, and
neither side sees the other's later assignments. Borrows and allocation requests are for forks and parallel
collections alone; futures and tasks take snapshot entries and an answer plan or supervision, generators and safe
callables snapshot entries only (`InvalidCapture` otherwise). A plan naming an assign-once binding is redundant.

## Answer plans and supervised children

Code offers ways to go on around an expression: `aBlock withRestart: #useValue do: [ :value | … ]` for the
handlers of its own process (`e restarts`, `e hasRestart: #useValue`, `e invokeRestart: #useValue with: 5`), and
`aBlock withRestart: #useValue offering: { #value -> #scalar } do: [ :value | … ]` for its creator and for plans
too. Choosing one unwinds to that expression, whose value the restart's block answers.

- **A plan**: `AnswerPlan on: anExceptionClass choose: #name with: { … }` (`onExactly:`, `onTagOf:`,
  `onEveryExceptionChoose:with:`; `times:` for more than once in each child). `,` joins entries, and the first that
  fits applies, so a subclass comes before its superclass. It goes with `futureAnswering:`,
  `Task execute:answering:`, `fork:answering:`, `parallelCollect:answering:`, `parallelDo:answering:`, the
  reductions, `Transaction atomic:answering:`, or into the `under:` plan with `,`.
- **Supervision**: `futureSupervised`, `Task executeSupervised:`, `forkSupervised:`, `parallelCollectSupervised:`, or
  `CapturePlan supervised` in the `under:` plan. The child waits at the signal; its creator's `value`, `join` or
  `awaitOutcome` signals `RestartOffered`, to be answered with `offered answer: #name with: x` or
  `offered decline`. `awaitOutcomeOrOffer` answers the offer as an object. `isPending` asks nobody, so a loop
  over it may wait for ever. Nor does the end of a scope's body: without a `join` or a `value` a supervised fork
  that waits fails.
- **On offer without a restart**: a division by zero offers `#resume` by itself, for a number, a Character, nil, true
  or false: `AnswerPlan on: ZeroDivide choose: #resume with: { 0 }`. So a supervised child waits at every division by zero
  that nobody in it handles.
- **Not on offer**: any other error around which the child has offered nothing, a `MessageNotUnderstood` for one. Offer a
  restart around the expression.
- **Afterwards**: a failure's `lapsedOffer` tells what was on offer, and `lapsedOffer planChoosing: #name with: { x }`
  makes the plan for another run (`planChoosing: #name` for a restart without a parameter).

```smalltalk run
| var rate child |
rate := 3.
child := [ rate * ([ Error signal: 'no amount' ]
    withRestart: #useValue
    offering: { #value -> #scalar }
    do: [ :value | value ]) ]
        futureUnder: #(rate) asCapturePlan , (AnswerPlan on: Error choose: #useValue with: { 9 }).
child value
"=> 27"
```

## Safe callables

`aBlock asSafeCallable` (`asSafeCallableUnder: aPlan`) makes an immutable template of the code
and its captures: shareable, so children, callbacks and actor messages may carry it. It runs
synchronously in whichever process invokes it (`value`, `value:`, `value:value:`,
`valueWithArguments:`), each invocation with fresh private cells. Shareable is not pure: its body
may still write what the invoker may write.

```smalltalk run
| var total tally |
total := 100.
tally := [ :amount | total := total + amount. total ] asSafeCallableUnder: #(total).
{ tally value: 5. tally value: 7. total }
"=> #(105 107 100)"
```

## Regions, borrows and allocation leases

Lendable storage lives in an `OwnedRegion` (`OwnedRegion create`; owner-bound, refused inside a
transaction), in a `SharedRegion`, whose `control` registers and lends in the same way, or is a `SharedStorage`
(below). `region allocateDuring: [ … ]` allocates into it; registrations name what can be
lent: `region registerRangeOf: anArray from: first length: count`, `registerDisjointRanges: {
{ anArray. first. count } … }` (all or none), `registerSubregionContaining: members`, and `region
control wholeRegionFootprint`.

- `BorrowRequest readOnly: f` (every callback reads, nobody writes), `exclusive: f` (one child
  reads and writes), `exclusiveEach: fs` (footprint *i* to callback or fork *i*; overlapping ones
  are `InvalidFootprint`), `sequential: f` (each callback in turn, in input order);
  `exclusive:delegation:` with `#readOnly` or `#partition` lets the borrower lend on.
- While a footprint is lent the owner's access to it signals `AccessSuspended`; a second
  exclusive borrow of it is `BorrowConflict`; a callback's access outside what it holds is
  `OwnershipError`. Borrows return when the child settles, before its outcome is visible.
- A borrow authorizes access to existing storage, not allocation. A structured child allocates
  under its default allocation lease: in the domain its invoker had selected when it was
  accepted. `AllocationRequest private` gives it a region of its own (its objects then cannot be
  stored into the owner's graph: `BoundaryViolation`); `AllocationRequest into: region named:
  #growth` adds a lease the child selects with `(authority allocationNamed: #growth)
  allocateDuring: [ … ]`; `fromLease:named:`, `nondelegable` and `withQuota: words` refine it.

```smalltalk run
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

A `SharedStorage` is lent whole (`control footprint`) or in ranges, each a pair of the first slot and the length. A slot
that is lent exclusively belongs to its child until the child has ended; the others stay everybody's:

```smalltalk run
| control storage slots |
control := SharedStorage managedSize: 3 initial: 0.
storage := control readWrite.
slots := control registerDisjointRanges: #( #(1 1) #(2 1) ).
#(1 2)
    parallelDo: [ :i | storage at: i put: i * 10 ]
    under: (BorrowRequest exclusiveEach: slots).
{ storage at: 1. storage at: 2. storage at: 3 }
"=> #(10 20 0)"
```

## Actors

`Actor spawn: aClass` (`spawn:with: anActorSpec`) creates the actor, runs its first turn —
`aClass newActorBehaviour: arguments`, which answers `self new` unless your class side builds the
behaviour from the spec's `arguments:` — and answers its `ActorControl`, owner-bound: `reference`
(to its creator only), `state`, `close`.

- `ActorSpec named: 'ledger'`, or the cascade `ActorSpec build: [ :spec | spec name: 'ledger';
  capacity: 16; admission: #wait; arguments: #(1000 5) ]`; also `unbounded`, `pool:`,
  `priority:` and `reporter:` (an `ActorReference` that receives `actorFailure:` reports).
- `ActorReference` (shareable, `==` is actor identity): `send: #sel`, `send:with:`,
  `send:with:with:`, `send:withArguments:` (one-way; answer the reference); `request: #sel`,
  `request:with:`, `request:with:with:`, `request:withArguments:` (answer a `Task`: `value`,
  `awaitOutcome`, `cancel`); `name`, `state`, `isAccepting`, `isTerminated`.
- Arguments must be shareable — values, actor references, protocol objects — and blocks never
  are (`BoundaryViolation` before anything is accepted). A reply must be shareable too.
- Turns run one at a time, each in a fresh process, in acceptance order; one sender's sends to one
  actor keep its order. A method answering the behaviour itself answers its reference.
- `Actor current` is the running turn's reference (nil outside a turn); a future started in a turn
  captures it, never `self`. `Actor currentControl` lets a turn close its own actor.
- Errors: `MailboxFull` (a full mailbox under `#reject`), `ActorUnavailable` (closing or
  terminated), `ActorTerminated` (a queued request that `close` drained), `TransactionEffectError`
  (spawn or send inside a transaction).

A one-way message that fails goes to the reporter, not to the sender, and the actor goes on:

```smalltalk run
| log |
log := (Actor spawn: OrderedCollection) reference.
log send: #removeFirst.
(log request: #size) value
"=> actor (unnamed): #removeFirst failed: Error: Collection is empty"
"=> 0"
```

## Shared storage

- `SharedStorage size: n initial: x` answers a `SharedReference`: `at:`, `at:put:`, `size`,
  `readOnly` (an attenuated reference; writes through it are `OwnershipError`). Each access is
  one atomic event; a stored value must be shareable. `SharedStorage managedSize: n initial: x` answers its control
  instead: `readWrite` and `readOnly` answer references, and it registers ranges to lend (above). While a slot is
  lent exclusively, `at:` and `at:put:` there signal `AccessSuspended` to everybody else, and `awaitAt:` and
  `awaitAt:put:` wait; while it is lent read-only, that goes for `at:put:` alone.
- `SharedQueue new: n` (16 by default): any number of producers and consumers; each operation is a
  transaction. `SharedQueue new: n producers: #one consumers: #one` needs none and takes 2.5 times fewer
  instructions, for one process on each side, which nothing checks. `nextPut:` waits while full, `next`
  while empty: the process sleeps, and a wait that nobody can end is part of a deadlock report;
  `nextOrNil`, `peek`, `isEmpty`, `isFull`, `size` don't wait.
- `SharedDictionary new: buckets` (32 by default): keys are values; any number of writers, each
  update a transaction of its own (part of the caller's inside one); `at:put:`, `at:ifAbsent:`,
  `at:ifAbsentPut:`, `removeKey:`, `keys`, `values`, `do:` over a consistent snapshot.
- `SharedCache new: buckets`: `at:ifAbsentPut:` and `at:put:` without a transaction; a fill may
  be lost under contention, a bucket is never inconsistent; no enumeration. It never forgets by
  itself; `SharedCache new: buckets keeping: 1000` keeps about 1000 entries, and the oldest fills go
  first (`limit`).
- `SharedRegion create`: ordinary objects many processes read and write slot by slot;
  `allocateDuring:` allocates into it; stores of owned objects are refused.

A queue, dictionary or cache is a process-owned facade: pass its `reference` and build the other
side's facade with `on:`.

```smalltalk run
| queue ref producer |
queue := SharedQueue new: 4.
ref := queue reference.
producer := [ | out |
    out := SharedQueue on: ref.
    1 to: 6 do: [ :i | out nextPut: i * i ].
    #done ] future.
((1 to: 6) collect: [ :i | queue next ]) , { producer value }
"=> #(1 4 9 16 25 36 #done)"
```

## Transactions

`Transaction atomic: [ … ]` answers the block's value; `Transaction isActive` tells whether one
runs; `Transaction afterCommit: [ … ]` runs a block after the outermost commit (at once outside a
transaction; never after an abort or for a discarded attempt). The `Transcript` writes that way
inside one. A nested `atomic:` is flattened into the enclosing one; `Transaction atomicNested:`
is a closed child whose writes are discarded when an exception escapes it, so the enclosing
transaction can recover and commit:

```smalltalk run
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

Inside a transaction: reads and writes of owned objects, shared storage and shared regions; the
shared queues, dictionaries and caches; `parallelCollect:`, `parallelDo:` and the reductions
(each callback a closed child transaction, established in input order, later ones running ahead
up to `--speculation-window` positions, 16 by default); `atomicNested:`. Refused before effect
with `TransactionEffectError`: futures, tasks, waiting on any of them (a finished one too),
cancellation, actor spawns and sends, task scopes, `parallelCollectTransfer:`, I/O, clocks,
creating regions, registrations, shared storage, and code changes. A `Warning` or `Notification`
stays inside unless a handler there forwards it with `pass` or `outer`. Then it leaves the transaction, whose writes
are discarded, and where nobody outside handles it the expression signals `TransactionFailure` (`reason`
`#defaultActionReturned`, `cause` the exception).

A handler that enters a transaction and leaves it by `return:`, `retry` or `resume:` discards what the transaction
wrote, without an error. Let the transaction end first:

```smalltalk run
| cell |
cell := SharedStorage size: 1 initial: 0.
{ [ Error signal ] on: Error do: [ :e | Transaction atomic: [ cell at: 1 put: 1. e return: 5 ] ].
  cell at: 1.
  [ Error signal ] on: Error do: [ :e | e return: (Transaction atomic: [ cell at: 1 put: 1. 5 ]) ].
  cell at: 1 }
"=> #(5 0 5 1)"
```

After an abort the handler outside receives a reconstruction that cannot be resumed (`resume:`
signals `TransactionBoundaryError`). An application exception arrives as itself only when its class
header declares a typed escape schema (`#escapeSchema`; not inherited); otherwise the handler
outside gets a `TransactionFailure`: `tag` (the class name or the schema's tag), `messageText`
(the tag), `description` (`messageText`, `fieldAt:ifAbsent:`, `causes`, `isOmitted`, `isTruncated`),
`isDescriptive`, `reason`, `origin` (`#error` for an `Error`). The same schema decides how a
failure crosses from a future. The schema's form and kinds: [lessons.md](lessons.md), "Failures
across an abort".
