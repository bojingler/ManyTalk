# Example 6 — An actor wait cycle and a non-reentrant asynchronous composition avoiding it

Spec: §33.6 item 6, §13.1, §15.9, §31.1. Executable form:
`corpus/Examples-ProgrammingModel/Example06ActorWaitCycle.class.st` (matrix row E-33.6-06) with
the actor behaviours `ExampleWarehouse`, `ExamplePricer` and `ExampleQuoteClient`. Run it with
`manytalk test --filter Example06` (both executors: add `--parallel`). Written against the actor
runtime of ADR-017 (milestone M3).

## The actors

A warehouse holds a stock. A pricer prices the stock — three per item — and has to ask the
warehouse for it. A client wants a quote. Each is an actor: a behaviour object only its own turns
touch, reached through an `ActorReference` by messages that carry values and actor references,
never blocks (§15.1, §34.1).

```smalltalk
warehouse := (Actor spawn: ExampleWarehouse
    with: (ActorSpec build: [ :spec | spec name: 'warehouse'; arguments: 10 ])) reference.
pricer := (Actor spawn: ExamplePricer with: (ActorSpec named: 'pricer')) reference.
```

## The cycle

The obvious way to quote is to let the warehouse ask the pricer and wait for the answer:

```smalltalk
ExampleWarehouse >> quoteThroughPricer: aPricer
    ^ (aPricer request: #priceStockOf: with: Actor current) value

ExamplePricer >> priceStockOf: aWarehouse
    ^ (aWarehouse request: #stock) value * 3
```

`warehouse request: #quoteThroughPricer: with: pricer` starts a warehouse turn that waits for the
pricer. The pricer's turn asks the warehouse for its stock — and that request cannot start: an
actor has at most one active turn, and a turn that waits stays active (§13.1). The pricer's
request is queued behind the very warehouse turn that waits for the pricer. Neither proceeds.

The runtime does not resolve the cycle, and it must not resolve it behind the program's back
(§15.9.1): it never starts a second warehouse turn while the first is active, never runs the
queued request on the waiting turn's process, never releases the warehouse's authority while its
turn still looks active. What it does is show the cycle:

```smalltalk
RuntimeDiagnostics waitChains detect: [ :chain |
    (chain at: 1) anySatisfy: [ :edge | (edge at: 2) = 'warehouse' ] ]
"→ { { { 7. 'warehouse'. #future. #active. 'pricer'. 9. true }.
       { 9. 'pricer'. #future. #queued. 'warehouse'. 7. true } }.
     true }"
```

One chain `{ edges. cycle }` (the pids are illustrative), marked as a cycle. Each edge names the waiting process and the
actor whose turn it is, the logical wait (`#future`), the destination actor, whether the awaited
request is `#active` (the destination's turn is running it) or `#queued` (it waits behind the
destination's active turn), the turn it depends on, and that the edge is known — the runtime
follows requests, futures, transfer claims and mailbox capacity; a wait it cannot follow (a
checkpoint, a service, a sleep) is an edge marked unknown (§31.1). The records are read-only and
hold names, pids, Symbols and Booleans: diagnostics, not access to the actors' contents.

Only a declared protocol may affect the cycle (§15.9.1). Cancelling the quote request delivers
cancellation to the waiting warehouse turn, which ends; the pricer's request then starts in a
fresh warehouse turn, and the pricer finishes:

```smalltalk
quote := warehouse request: #quoteThroughPricer: with: pricer.
quote cancel.
quote awaitOutcome isCancelled.     "true"
```

## The composition that avoids it

The correlation-identifier pattern of §15.9.2 never keeps a turn waiting for a dependency that
needs its own actor. The warehouse records what it needs, hands the work on, and returns:

```smalltalk
ExampleWarehouse >> startQuoteWith: aPricer notifying: aClient
    | id |
    lastQuote := lastQuote + 1.
    id := lastQuote.
    quotes at: id put: (Array with: version with: aClient).
    aPricer send: #price:for:acknowledgingTo:
        withArguments: (Array with: id with: Actor current with: aClient).
    ^ id

ExamplePricer >> price: anId for: aWarehouse acknowledgingTo: aClient
    | stock |
    aClient send: #quoteStarted: with: anId.
    stock := (aWarehouse request: #stock) value.
    aWarehouse send: #quoted:price: with: anId with: stock * 3

ExampleWarehouse >> quoted: anId price: aPrice
    | started client |
    (quotes includesKey: anId) ifFalse: [ ^ self ].
    started := quotes removeKey: anId.
    client := started at: 2.
    (started at: 1) = version
        ifTrue: [ client send: #quote:completedAt: with: anId with: aPrice ]
        ifFalse: [ client send: #quoteIsStale: with: anId ]
```

The pricer still asks the warehouse for its stock, but now the warehouse's starting turn has
returned: a later warehouse turn, which waits for nothing, answers at once. The pattern is safe
for this reason only — the information-serving turn does not itself wait for the unfinished work
on the pricer (§15.9.2).

The completion turn revalidates. An identifier the warehouse does not hold — a duplicate
completion, or a stranger's — is ignored. Turns of the warehouse may have run between the start
and the completion, and the completion turn must not assume that the state is as it was
(§15.9.2): the example restocks while the pricer is busy elsewhere, and the completion finds the
stock version changed and tells the client the quote went stale instead of completing it with a
price for stock that no longer exists.

## Three distinct notifications

Ending a request turn establishes that request's outcome; sending later work does not defer the
reply (§15.9.5). The example keeps three things apart:

| What | How it arrives | In the example |
|---|---|---|
| The result of the initiating turn | the reply to the start request | `id := (warehouse request: #startQuoteWith:notifying: with: pricer with: client) value` — the correlation identifier, before any price exists |
| The acknowledgment that work started | a one-way message from the worker | the pricer's `quoteStarted: id` to the client |
| A later computation's completion notification | a one-way message after revalidation | the warehouse's `quote: id completedAt: 30`, or `quoteIsStale: id` |

A protocol that wants "reply when the later computation completes" needs a separately declared
completion-endpoint or deferred-reply protocol with its own authority, lifetime, cancellation and
termination rules (§15.9.5); a later message to a client actor is the baseline.

## Why this matters

- Exclusion is structural: a queued message has no process, so no scheduling decision, helping
  or inlining can run it early. The price is that a request cycle deadlocks — logically, not
  physically: the workers are free (§13.1), and diagnostics name the cycle (§31.1).
- The safe compositions — the correlation identifier here, the independent coordinator of
  §15.9.3 (`ActorReference`'s class comment) — keep every turn short and every dependency on an
  actor's state in that actor's later turns.
- The tests of the stage-3 rows exercise the same machinery in `corpus/Conformance-Actors`:
  F-34.3-114 and F-34.3-117 the cycle, F-34.3-118 the revalidating completion.
