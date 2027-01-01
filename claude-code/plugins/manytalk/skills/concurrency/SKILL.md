---
name: concurrency
description: >-
  ManyTalk concurrency for application code, above all which construct fits which job: futures
  and tasks, TaskScope forks, parallel collections and reductions, actors and their mailboxes,
  ownership, regions, borrows and the one under: plan, SharedStorage, SharedQueue and
  SharedDictionary, Transaction atomic:, and Level 0; the boundary errors (BoundaryViolation,
  InvalidCapture, OwnershipError, TransactionEffectError, MailboxFull) with their fixes, and
  deterministic tests. Use when ManyTalk code runs work in another process, shares state between
  processes, uses an actor or a transaction, or meets one of those errors or a deadlock.
---

# Concurrency in ManyTalk

ManyTalk has no data races by construction. Every identity object belongs to exactly one owner —
the process or actor that made it, or a region — and every operation that starts work elsewhere
checks at the boundary, before the work exists, what that work captures. Concurrent code is
therefore mostly a matter of choosing the construct whose boundary fits the job. This skill is
that choice, the errors the boundary raises with their fixes, and how a test of concurrent code
stays deterministic.

Related skills: `manytalk:language` for the temporaries (`| x |` assign-once, `| var x |` a
mutable cell) and the basics of the `under:` keyword; `manytalk:diagnostics` for observing
processes, actors, wait chains and attempts; `manytalk:testing` for schedule scripts and
checkpoints; `manytalk:workflow` for the tool loop.

## What may cross into another process

| Crosses | Never crosses |
|---|---|
| Values, by copy: numbers, Characters, Strings, Symbols, value objects, array literals, Intervals, Associations of values, a read-only copy of an Array of values (`asReadOnlyCopy`) | Identity objects a process or an actor owns: an `Array new:`, an `OrderedCollection`, a `Dictionary`, an instance of your own `IdentityObject` subclass — and `self` when it is one |
| An assign-once temporary bound to such a value (imported by copy, no plan) | A `var` cell that the operation's `under:` plan does not snapshot |
| Shared objects: a `SharedReference` (what `SharedStorage size:initial:` answers, or a queue's or dictionary's `reference`), the objects of a `SharedRegion`, classes | An ordinary block: convert it with `asSafeCallable` |
| Protocol objects: `Future`, `SafeCallable`, `ActorReference`, `CancellationCapability`, `Outcome` | Owner-bound handles: `Task`, `ActorControl`, `TaskScope`, `ScopedResult`, `OwnedRegion`, `RegionControl`, leases |

A structured child (a fork, a parallel callback) may also reach owned storage its operation's plan
lends it, and what it allocates belongs to its invoker. A refused operation has no effect at all.
The compiler warns ahead of time about the two captures it can see — `self` of an identity class
(written, or through an instance variable) and an unsnapshotted `var` cell — in `manytalk build`,
`manytalk run` and the warnings of an `evaluate` reply; that a temporary holds an owned object is
known only when the code runs.

## The job → the construct

| The job | The construct |
|---|---|
| Compute something elsewhere and use the result later | `[ … ] future`, then `value` |
| …and be able to cancel it, or hand its result to others | `Task execute: [ … ]`: `cancel`, `observation` (a shareable `Future`), `cancellation` (a capability) |
| Go on whatever happened to a dependency (supervision) | `aFuture awaitOutcome`: the `Outcome` as data, never signalled |
| Recover from an error inside a child and let the child go on | a restart that the child offers, chosen by an answer plan or by its creator (see Recovering from a child's error) |
| Several pieces of work that belong together: none outlives the operation, a failure cancels the rest | `TaskScope run: [ :scope \| … scope fork: [ … ] … scope join ]` |
| The same work for every element; results in input order | `parallelCollect:`, `parallelDo:` |
| Combine many elements with an associative operation | `parallelReduce:initial:` (a fixed tree: `parallelReduceFixed:initial:`); a sequential fold stays `inject:into:` |
| Sort many values | `parallelSort`, `parallelSort:` |
| Let structured children read, fill or grow the owner's objects | an `OwnedRegion` and a `BorrowRequest` in the `under:` plan (see Lending) |
| Give each child slots of its own in shared cells | a `SharedStorage` lent in ranges, by the same plan (see Lending) |
| One owner of mutable state, many clients, updates one at a time | an actor: `Actor spawn:`, `send:`, `request:` |
| A few cells several processes read and write | `SharedStorage size:initial:`, compound updates in `Transaction atomic:` |
| Hand elements from producers to consumers | `SharedQueue new:` (any number on each side), `SharedQueue new: n producers: #one consumers: #one` (quicker, one each) |
| A dictionary or a cache many processes update | `SharedDictionary` (every update a transaction); `SharedCache` (a lost fill allowed) |
| Ordinary objects many processes read and write | `SharedRegion create`, `allocateDuring:` |
| Several updates seen together or not at all | `Transaction atomic: [ … ]` |
| Pass code to children or actors | `aBlock asSafeCallable` |
| A lazy sequence produced by another process | `Generator on: [ :yielder \| … ]` |
| Faster pure sends without changing the code | Level 0, a session flag — not a construct |

Choose structured work (a scope, a parallel collection) when the work is part of one operation:
it cannot leak, it may borrow the owner's data and its failures arrive aggregated. Choose an
independent future or task when the work outlives the code that starts it. Choose an actor when
state needs one owner and an order of updates; shared storage when it needs many writers.

## Futures and tasks

`value` waits for the result; the future's block captures only bindings it may take:

```smalltalk run
| prices total |
prices := #(120 80 45).
total := [ prices inject: 0 into: [ :sum :each | sum + each ] ] future.
total value
"=> 245"
```

The same block over an `OrderedCollection` is refused before the future exists; the message names
the capture and the fix (here: capture `basket asArray asReadOnlyCopy`):

```smalltalk refused
| basket |
basket := OrderedCollection with: 120 with: 80.
[ basket size ] future value
"=> it captures basket (an OrderedCollection): a process-owned object cannot cross the boundary"
```

A failure in the child reaches `value` as an exception — of its own class when the class declares
a typed escape schema (most kernel exceptions do), otherwise `IndependentFailure` with a
description. A
result must cross back too: a future answering a fresh `OrderedCollection` fails with
`BoundaryViolation` at `value`. `Task execute:` answers a control handle that only its creator
may use; a cancelled producer signals `ProducerCancelled` at `value`, an ordinary error of the
observer, while `awaitOutcome` answers the outcome as data:

```smalltalk run
| task |
task := Task execute: [ Checkpoint await: #never ].
task cancel.
{ task observation awaitOutcome isCancelled.
  [ task value ] on: ProducerCancelled do: [ :e | e return: #fallback ] }
"=> #(true #fallback)"
```

Cancellation is cooperative: it is delivered at waits, joins and the VM's safe points, `ensure:`
blocks run, and no handler can resume or suppress it.

## Structured work: task scopes and parallel collections

`fork:` answers a `ScopedResult` whose `value` waits for that child alone; `join` waits for all,
and `run:` answers only after every child has settled:

```smalltalk run
TaskScope run: [ :scope |
    | first second |
    first := scope fork: [ (1 to: 1000) inject: 0 into: [ :a :b | a + b ] ].
    second := scope fork: [ 6 * 7 ].
    scope join.
    first value + second value ]
"=> 500542"
```

An owner that has what it needs stops the rest with `scope cancel` and goes on: the join then
returns once they have settled, and the owner is not cancelled. Where the first result of any child
will do, the owner sends `scope keepSettled` before the first fork and asks `scope nextSettled`, which
answers the `ScopedResult` of whichever child settles next.

A failing child cancels its unfinished siblings and the join signals a `ScopeFailure` whose
`failures` describe the children's failures by position. The `ensure:` blocks that a sibling has
entered run; one that is cancelled before its body began runs none of it, so the second child waits
here until the first is under way:

```smalltalk run
| log |
log := SharedStorage size: 1 initial: #waiting.
[ TaskScope run: [ :scope |
    scope fork: [
        [ log at: 1 put: #running.
          [ true ] whileTrue: [ Processor yield ] ] ensure: [ log at: 1 put: #cleanedUp ] ].
    scope fork: [
        [ (log at: 1) == #running ] whileFalse: [ Processor yield ].
        Error signal: 'the second child fails' ].
    scope join ] ]
    on: ScopeFailure
    do: [ :failure | failure return: { failure positions asArray. log at: 1 } ]
"=> #(#(2) #cleanedUp)"
```

A parallel collection runs one callback per element, each a logical process of its own, and
answers in input order; a failure arrives as a `CollectionFailure`:

```smalltalk run
| factor |
factor := 3.
#(1 2 3 4) parallelCollect: [ :each | each * factor ]
"=> #(3 6 9 12)"
```

Ordinary failure rolls nothing back: what a failed child wrote before it failed stays. Inside
`Transaction atomic:` each callback is a closed child transaction instead, and a failed one leaves
nothing ([references/lessons.md](references/lessons.md)).

## Recovering from a child's error

A child that fails has unwound, and only a description of its failure comes back. Where the work could go on
with something else, the code offers a restart, and somebody outside the child chooses it. `offering:`
declares what the restart's block takes; without it (`withRestart:do:`) a restart serves the handlers of its own process
alone. An answer plan is the choice made in advance:

```smalltalk run
#('12' 'x' '30')
    parallelCollect: [ :text |
        [ (text allSatisfy: [ :c | c isDigit ]) ifFalse: [ Error signal: 'no number: ' , text ].
        text asInteger ]
            withRestart: #useValue
            offering: { #value -> #scalar }
            do: [ :value | value ] ]
    answering: (AnswerPlan on: Error choose: #useValue with: { 0 })
"=> #(12 0 30)"
```

A supervised child stops at the error instead and asks its creator, whose own wait signals `RestartOffered`:

```smalltalk run
| child |
child := [ [ Error signal: 'no rate' ]
    withRestart: #useValue
    offering: { #value -> #scalar }
    do: [ :value | value * 3 ] ] futureSupervised.
[ child value ]
    on: RestartOffered
    do: [ :offered | offered answer: #useValue with: 14 ]
"=> 42"
```

A handler inside the child goes first; without an answer the child fails with its first error. Whoever creates a
supervised child must wait on it, since it may wait for them. The forms, and what cannot be answered:
[references/constructs.md](references/constructs.md), "Answer plans and supervised children".

## Lending the owner's data: regions, borrows and leases

A callback may not capture an object its invoker owns — it would be a race — unless the
operation's one `under:` plan lends it. Lendable storage lives in an explicit `OwnedRegion` or
`SharedRegion`, or is a `SharedStorage`, whole or in ranges of its slots:

```smalltalk run
| region rates |
region := OwnedRegion create.
rates := region allocateDuring: [ Array with: 2 with: 3 ].
#(10 20 30)
    parallelCollect: [ :price | price * (rates at: 1) ]
    under: (BorrowRequest readOnly: region control wholeRegionFootprint)
"=> #(20 40 60)"
```

Each callback can fill its own part of one Array: register disjoint ranges and lend range *i* to
callback *i*. A store outside its range is an `OwnershipError`; overlapping ranges are refused with
`InvalidFootprint` before any callback runs:

```smalltalk run
| region buffer halves |
region := OwnedRegion create.
buffer := region allocateDuring: [ Array new: 6 ].
halves := region registerDisjointRanges: { { buffer. 1. 3 }. { buffer. 4. 3 } }.
#(1 4)
    parallelDo: [ :first | first to: first + 2 do: [ :i | buffer at: i put: i * i ] ]
    under: (BorrowRequest exclusiveEach: halves).
buffer
"=> #(1 4 9 16 25 36)"
```

A plan is one value: `#(total)` is the shorthand of `CapturePlan snapshotting: #(total)`, and `,`
composes requests (`(BorrowRequest exclusive: slot) , (AllocationRequest into: region named:
#growth)`). Futures and tasks take snapshot entries and an answer plan or supervision, generators and safe
callables snapshot entries alone; none of them borrows. While a
footprint is lent, the owner's own access to it signals `AccessSuspended`. A structured child
allocates in the domain its invoker had selected — select the region around the scope
(`region allocateDuring: [ TaskScope run: … ]`) and a child can install new nodes into a borrowed
slot. Details and the allocation leases: [references/constructs.md](references/constructs.md).

## Actors

An actor is a behaviour object that only its own turns touch, one turn at a time, in the order
the messages were accepted. Any class can be a behaviour (`newActorBehaviour:` answers `self new`,
or the instance your class side builds from the spec's `arguments:`). Messages carry values,
actor references and protocol objects, never blocks; `send:` is one-way, `request:` answers a
`Task` whose `value` is the reply:

```smalltalk run
| counts |
counts := (Actor spawn: Dictionary) reference.
counts send: #at:put: with: #hits with: 1.
counts send: #at:put: with: #misses with: 2.
(counts request: #at: with: #hits) value + (counts request: #size) value
"=> 3"
```

A mailbox holds `Actor defaultMailboxCapacity` (1024) queued messages and refuses a send beyond
it with `MailboxFull`; `ActorSpec build: [ :spec | spec name: 'ledger'; capacity: 16; admission:
#wait ]` makes senders wait instead. A reply cannot carry the actor's own objects (answer a value
or a read-only copy), a one-way failure goes to the actor's reporter (by default the Transcript)
and the actor goes on. A turn that waits stays the active turn, so a request to its own actor, or
a cycle of requests between actors, never completes: `manytalk run` ends with a `deadlock:`
report naming the cycle, and a live evaluation runs into its time limit. Keep turns short and
use a correlation identifier or an independent coordinator
([references/lessons.md](references/lessons.md)).

## Shared storage and transactions

`SharedStorage size:initial:` answers a `SharedReference` to versioned cells: every `at:` and
`at:put:` is one atomic event, and a stored value must be shareable. A compound update — read,
compute, write — is atomic only inside `Transaction atomic:`; without it, updates are lost:

```smalltalk run
| plain atomic |
plain := SharedStorage size: 1 initial: 0.
atomic := SharedStorage size: 1 initial: 0.
((1 to: 4) collect: [ :w |
    [ 1 to: 500 do: [ :i |
        plain at: 1 put: (plain at: 1) + 1.
        Transaction atomic: [ atomic at: 1 put: (atomic at: 1) + 1 ] ] ] future ])
    do: [ :each | each value ].
{ (plain at: 1) < 2000. atomic at: 1 }
"=> #(true 2000)"
```

A conflicting attempt runs again from its start, invisibly, so the block may run more than once:
an effect that must happen once goes after the transaction or into `Transaction afterCommit:`.
Effects without a transactional variant — creating or waiting for a future, actor sends, task
scopes, I/O, clocks, creating regions or storage, code changes — are refused before they happen
with `TransactionEffectError`. An exception no handler inside accepts aborts the transaction:
every write is undone, owned objects and `var` cells included, and the handler outside receives a
reconstruction that cannot be resumed:

```smalltalk run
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

Your own exception class arrives as itself only when it declares a typed `#escapeSchema`;
otherwise the handler outside receives a `TransactionFailure` whose `tag` is the class name, and
`on: YourError do:` does not run ([references/lessons.md](references/lessons.md), "Failures
across an abort", shows a schema).

## Level 0

Level 0 runs sends of pure methods ahead on other workers while the method that sent them goes
on. It is off by default and turned on per session: `--level0` (restricted) or `--level0=broad`
for `manytalk run`, `test` and `serve`. The answers are the reference language's with the flag or
without; only the time changes. Level 0 adds no syntax, pragma or message, so an application
never depends on it, and `RuntimeDiagnostics levelZero` and `levelZeroMode` are diagnostics that
no program decision may read:

```smalltalk run
RuntimeDiagnostics levelZeroMode
"=> #disabled"
```

It gains for a method with several independent sends of pure methods of 100 µs or more each
(under `--level0=broad` also when stores to the method's own objects separate them), and only with
several workers (the default of `run` and `serve`; `--parallel` for `test` and `mcp`); loops, collection blocks and work inside a transaction gain nothing. Put a
method's effects before its long pure work, not after it.

## Testing concurrent code deterministically

`manytalk test --project .` runs every test under the reference executor: one worker, every
scheduling decision drawn from a seed (default 1), so a run replays exactly; sleeps end on a
virtual clock. `--seed N` replays another interleaving, `--seeds 1..100` explores many (the worst
outcome counts) and `--parallel` runs on real workers. `manytalk run` and `serve` run on real workers
without an option: their order differs between runs; `--reference` (or `--seed N` alone) makes it
repeat. Without one of these two `manytalk run` has no step limit: an endless loop runs until it is
stopped, so start one that may loop under a time limit; with them an evaluation ends after 200 million
steps (`step budget exhausted`). A run in which every process waits ends
with a `deadlock:` report naming the wait chains. To force one interleaving, code passes named
points (`Checkpoint reach: #name`, a no-op until a script declares the name) and a test installs a
`ScheduleScript` with `runSchedule:during:` — `manytalk:testing` covers both. In the live image
`run_tests` skips a test that installs a schedule script ("run this test with manytalk test
--project"). Assert what holds in every schedule: results come in input order and failures are
listed by position, but which siblings fail before a cancellation reaches them depends on the
schedule.

## In the live image

Every `evaluate` runs as one turn of the workspace's evaluator actor (`Actor current` is its
reference), so what an evaluation allocates is actor-owned ("an actor-owned object cannot
cross"), a request to `Actor current` never completes, and each evaluation is a fresh process: a
`Task` or an `ActorControl` an earlier evaluation created refuses a later one with
`OwnershipError` ("only the principal of a task may cancel it"). In the evaluation that creates
them, take the handles that travel — `task observation`, `task cancellation`, `control
reference` — or create, use and close in one evaluation. `image_info`'s `executor` and `workers`
say what runs the image: the plugin's server runs the reference executor — one worker, every
scheduling decision drawn from seed 1 —, where parallel work is correct but gains no speed; a
server the user started with `manytalk serve --mcp` runs the parallel executor, and so may an
entry of the user's own (`--parallel`, `--workers N`; `manytalk:workflow`, section 11). There the
order in which processes settle and write differs from one evaluation to the next.

## References

- [references/constructs.md](references/constructs.md) — each construct's protocol: futures,
  tasks and outcomes; scopes, parallel collections, reductions and their failures; capture plans,
  answer plans and supervised children, regions, borrows and allocation leases; actors; shared storage; transactions and escape
  schemas; generators. Read it when writing code with one of them.
- [references/pitfalls.md](references/pitfalls.md) — the common mistakes, the error each raises
  with its message and the fix. Read it when an operation is refused or behaves unexpectedly.
- [references/lessons.md](references/lessons.md) — the curated cases: work over a receiver, safe
  callables, supervision, actor wait cycles and their compositions, graph growth, partial progress
  against rollback, failure export, failure latency and schedule-dependent failures. Read it when
  designing concurrent code.
