# Example 40 — A cleanup block that waits while cancellation is requested

Spec: §33.6 item 40, §8.4. Executable form:
`corpus/Examples-ProgrammingModel/Example40CleanupWaits.class.st` (matrix row E-33.6-40). Run it with
`manytalk test --filter Example40`.

```smalltalk
worker := Task execute: [
    [ self work ] ensure: [
        receipt := gateway release value.       "waits"
        log at: 3 put: #cleanupCompleted ].
    self goOn ].
worker cancel       "while the worker is in its cleanup block"
```

No cancellation request ends a cleanup block. While one runs, a request is recorded and its delivery
is deferred. The wait for `receipt` is therefore no cancellation point: it lasts until the future has
settled, answers its value, and the rest of the block runs. The cancellation is delivered after the
block, at the first cancellation point outside every cleanup block. `goOn` is not reached, and the
worker ends as cancelled.

A cleanup block may so wait for what it needs to give something back. The price is that nothing cuts
such a wait short: the worker, and every scope that waits for the worker, ends only after it. Keep
cleanup blocks short, and let them wait only for work that is certain to settle and does not itself
wait for the worker.

What a cleanup block cannot keep out is the outcome of an operation of its own. The join of a scope
that records Cancelled delivers cancellation there as elsewhere, and so ends the block (§8.4).
