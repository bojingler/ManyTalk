# Example 5 — How `awaitOutcome` handles producer cancellation as data while preserving observer cancellation

Spec: §33.6 item 5, §9.8, §8.8, §9.3. Executable form:
`corpus/Examples-ProgrammingModel/Example05AwaitOutcome.class.st` (matrix row E-33.6-05). Run it
with `manytalk test --filter Example05`. Written against `Future >> awaitOutcome` and `Outcome`
(ADR-011 C.4).

## Two ways to observe

`value` (and `join`) deliver the producer's outcome as **control** (§9.3): the result is answered,
the producer's safe failure is signalled, and the producer's cancellation is signalled as the
*cancelled-producer condition*, `ProducerCancelled` — an ordinary failure of the observer, which
it may handle and which, left unhandled, fails the observer (since the Foundation revision of
2026-10-19; before, it cancelled the observer too). Either way the observer leaves its normal
flow.

A supervisor that must carry on whatever happened to its dependency observes with `awaitOutcome`
instead (§9.8.1):

```smalltalk
dependency := Task execute: [ Checkpoint await: #never ].
dependency cancel.
outcome := dependency observation awaitOutcome.
outcome isCancelled
    ifTrue: [ #fallback ]
    ifFalse: [ outcome isFailed ifTrue: [ outcome failureDescription ] ifFalse: [ outcome result ] ]
```

`awaitOutcome` waits for the terminal outcome and answers it as **data**: an `Outcome` with exactly
one variant — `Succeeded` with the boundary-valid result, `Failed` with a safe
`FailureDescription`, `Cancelled` with a safe `CancellationDescription` (§9.8.2). It never signals
the producer's failure and never delivers the producer's cancellation; reading the variant and
the payload initiates no control transfer. The supervisor records the cancelled dependency and
uses a fallback.

Repeated observation (§9.8.4) answers fresh wrappers over the same established outcome: the
producer is not restarted, its cleanup not repeated, the payload identity preserved
(`outcome cancellationDescription == dependency observation awaitOutcome cancellationDescription`).

## Observer cancellation stays control

The wait inside `awaitOutcome` is a cancellation point *for the observer* (§9.8.3). Producer
completion and observer cancellation are distinct events:

```smalltalk
producer := Task execute: [ Checkpoint await: #never ].
log := SharedStorage size: 1 initial: nil.
observer := [ :pending |
    Task execute: [
        [ log at: 1 put: #waiting. pending awaitOutcome ]
            ensure: [ log at: 1 put: #cleanedUp ] ] ]
                value: producer observation.
[ (log at: 1) == #waiting ] whileFalse: [ Processor yield ].
observer cancel.
observer observation awaitOutcome isCancelled.     "true: the observer's own outcome"
log at: 1.                                         "#cleanedUp: its cleanup ran"
producer observation isPending.                    "true: the producer is untouched"
```

The loop before `observer cancel` lets the observer begin. A task that is cancelled before it has
begun runs nothing of its body, and so no `ensure:` block of it either.

A cancellation accepted against the observer while it waits is ordinary cancellation of the
observer: its wait ends without data, its `ensure:` blocks run, its own outcome is `Cancelled`.
Cancelling the observer's wait does not cancel the producer; the producer ends only through its
own control handle (`producer cancel`), and its outcome is data too.

## Why this matters

- A supervisor loop (§9.8.6) never has to catch its own cancellation to distinguish "my dependency
  was cancelled" from "I was cancelled": the first is a variant of the data it receives, the second
  is control it does not receive as data.
- `awaitOutcome` is a Level 0 observation barrier and forbidden inside a transaction even for a
  terminal producer (§9.8.5); it is not a scope join and claims nothing from a transfer endpoint.
- The outcome descriptions are read-only objects admissible for repeated observation: the
  supervisor may hand them on.
