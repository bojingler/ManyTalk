# Example 47 — Observing a cancelled producer in a cleanup block

Spec: §33.6 item 47, §9.3 ("Inside a cleanup block"), §9.8, §8.4. Executable form:
`corpus/Examples-ProgrammingModel/Example47ObservingInACleanup.class.st` (matrix row E-33.6-47). Run
it with `manytalk test --filter Example47`.

```smalltalk
[ self performWork ] ensure: [ cancelled value.        self releaseResources ]
[ self performWork ] ensure: [ cancelled awaitOutcome. self releaseResources ]
```

`cancelled` is a future whose producer was cancelled. `value` signals the cancelled-producer
condition, `ProducerCancelled`, an ordinary failure. Nothing in the first block handles it, so it
ends the block, and `releaseResources` is skipped. `awaitOutcome` answers the outcome as data, and
the second block runs to its end.

The observer's own cancellation changes neither:

| The observer | With `value` | With `awaitOutcome` |
|---|---|---|
| has no request against it | ends as a failure | completes |
| is requested to cancel while the block runs | ends as a failure | completes the block and ends as cancelled at its next cancellation point |
| is being cancelled, the block being part of it | ends as a failure that retains the cancellation | ends as cancelled |

Outside a cleanup block the middle row would differ: an observation is a cancellation point there,
and the pending request would be delivered instead of the condition.

In a cleanup block that has more to do, use `awaitOutcome`, or handle the failure in the block.
