# Example 22 — Explicit cancellation-capability delegation

Spec: §33.6 item 22, §8.11.4–8.11.5, §9.8. Executable form:
`corpus/Examples-ProgrammingModel/Example22CancellationDelegation.class.st` (matrix row
E-33.6-22). Run it with `manytalk test --filter Example22`. Written against `Task >> cancellation`,
`CancellationCapability >> cancel`, `isActive` and `Future >> awaitOutcome` (ADR-011 C.4), which
land with the second facilities round (WS-F2); the example errs until then.

## Authority is delegated, never implied

Example 21 shows that sharing an observation handle shares no control. Cancellation authority is
delegated by passing a **cancellation capability** (§8.11.4), which only a protocol already
authorising cancellation may issue (§8.11.5). The minimum task control handle issues one for its
task through an explicit operation:

```smalltalk
task := Task execute: [ Checkpoint await: #never ].
capability := task cancellation.      "principal only; a lifecycle-authority operation"
capability isActive.                  "true: the target is not terminal"
```

Issuance requires the handle's authorised principal, is a Level 0 barrier, is forbidden inside a
transaction and establishes no partially initialised capability on failure (§8.11.5).

## The capability is a bearer capability

```smalltalk
helper := [ :cap | [ cap cancel. #delegated ] future ] value: capability.
helper value.                                   "#delegated"
outcome := task observation awaitOutcome.
outcome isCancelled.                            "true: data, not control (§9.8.2)"
capability isActive.                            "false: its authority ended with the target"
capability cancel.                              "a no-op against the terminal target (§8.11.4)"
```

Explicitly passing the capability delegates exactly its stated permission — cancel its fixed
target — and nothing else: no access to the target's storage or live context, no result, no
scheduling control, no authority over unrelated activities (§8.11.4). The capability holds only
the target's identity hash and its own status; `isActive` is the one lifecycle fact it observes
(§8.11.2). Its authority ends with the target's lifecycle although the handle stays reachable;
the minimum protocol has no revocation or retargeting.

## The observation handle could not have done it

```smalltalk
task observation cancel.          "fails"
task observation cancellation.    "fails: an observation handle cannot be upgraded (§8.11.5)"
capability value.                 "fails: possession grants no result"
```

## In the kernel

`Generator >> close` cancels its producer through the control handle it holds, not through a
capability: the generator and its producer belong to the same creator. A supervisor that hands a
worker's cancellation to another party issues a capability and keeps the control handle; the
other party's `cancel` reaches the supervisor as a `Cancelled` outcome (example 5).
