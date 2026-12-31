# Example 21 — Observation-handle sharing without delegation of cancellation authority

Spec: §33.6 item 21, §8.11, §9.2, §9.6. Executable form:
`corpus/Examples-ProgrammingModel/Example21ObservationHandle.class.st` (matrix row E-33.6-21).
Run it with `manytalk test --filter Example21`.

## Two handles

`Task execute:` answers its creator an owner-bound **control handle** (§8.11.3). Its
`observation` is the attenuated **observation handle**, a `Future`: `state`, `value`, `join`,
`exception`, `awaitOutcome` — and nothing that controls the task (§8.11.2). Possession of an
observation handle does not imply authority over the observed activity (§8.11.1).

| Handle | Observe | Result | Cancel | Scheduling | Passage |
|---|---|---|---|---|---|
| observation (`Future`) | yes | yes | no | no | repeatedly shareable |
| control (`Task`) | yes | yes | its task | within its range | owner-bound, never ordinary data |

## Sharing the observation handle

The observation handle is repeatedly shareable under its protected protocol, so handing it to
another process is the ordinary way to let that process wait for the result:

```smalltalk
task := Task execute: [ 6 * 7 ].
observation := task observation.
helper := [ :handle |
    [ handle value -> ([ handle cancel. false ] on: Error do: [ :e | e return: true ]) ] future ]
        value: observation.
helper value.      "42 -> true: the result was joined, the cancellation attempt refused"
observation isCompleted.   "true"
```

The helper joins the result; its attempt to cancel fails because the handle has no cancellation
protocol; the task completes. Sharing the observation handle never silently shares cancellation
or scheduling authority (§8.11.1).

## What does not travel, and what cannot be upgraded

```smalltalk
[ :control | [ control cancel ] future ] value: task.     "BoundaryViolation before acceptance"
observation cancel.                                        "fails: no such protocol"
observation cancellation.                                  "fails: no path to a capability"
observation instVarAt: 1.                                  "fails: a runtime-protected handle"
```

The control handle is owner-bound and rejected at every boundary, even as an immutable binding
(§8.11.5, F-34.3-132). Reflection cannot recover a stronger handle, a cancellation capability or
an owner-bound control capability from an observation handle (§8.11.8, F-34.3-131): the handle's
slots are runtime-protected and its protocol is the whole of what it grants. Cancellation
authority travels only as an explicit capability — example 22.

## In the kernel

`TestRunner isolated` keeps the control handles of its test tasks and reads their outcomes
through the observation protocol (ADR-011 H.4); `Generator` keeps the control handle of its
producer so that `close` can cancel it, and exposes nothing else (H.7).
