# Example 11 — Shared callable state expressed through an explicit shared capability

Spec: §33.6 item 11, §4.14, §6.9.3–6.9.4, §7.5. Executable form:
`corpus/Examples-ProgrammingModel/Example11SharedCallableState.class.st` (matrix row E-33.6-11).
Run it with `manytalk test --filter Example11`.

## The question

A safe callable carries no live binding to its creator: a mutable lexical cell it references must
be snapshotted, and every invocation then works on a private copy of that cell (§6.9.4, example
10). So how do several invocations — in several processes — share state?

Not through the lexical environment. The minimum model never relocates a cell out of a live
activation (§6.8.5), and a cell-based attempt is rejected at construction:

```smalltalk
| var counter |
counter := 0.
[ counter := counter + 1 ] asSafeCallable.                        "InvalidCapture: no policy"
bump := [ counter := counter + 1 ] asSafeCallableUnder: #(counter).
[ bump value ] future value.                                      "1"
[ bump value ] future value.                                      "1 again: private cells"
counter.                                                          "0: the creator's cell is untouched"
```

`counter` is a `var` cell, snapshotted under the plan `#(counter)` — the one `under:` argument of
ADR-013; `bump`, assigned once, is an assign-once binding that the futures import by copy without
a plan (ADR-012).

## The answer: explicit shared storage

Shared state is shared storage (§4.14). `SharedStorage size:initial:` answers a `SharedReference`,
a bearer capability over versioned cells behind one access barrier. The reference is admissible
for repeated sharing (§4.14.3, §7.5), so a safe callable may capture it (F-34.3-147):

```smalltalk
shared := SharedStorage size: 2 initial: 0.
tally := [ :slot :n | shared at: slot put: n ] asSafeCallable.
left := [ tally value: 1 value: 10 ] future.
right := [ tally value: 2 value: 20 ] future.
left value. right value.
shared at: 1.    "10"
shared at: 2.    "20"
```

The template records the reference; every invocation, whichever process runs it, writes through
the same barrier; each `at:` and `at:put:` is one linearizable event (§4.14.2), and every stored
value is boundary validated before the cell changes (F-34.3-017). No lexical cell was shared.

## The capability keeps its mode

Read-only attenuation (§4.14.3) is the capability discipline made visible:

```smalltalk
readOnly := shared readOnly.
reader := [ :slot | readOnly at: slot ] asSafeCallable.
[ reader value: 1 ] future value.                                 "10"
writer := [ :slot | readOnly at: slot put: 0 ] asSafeCallable.
writer value: 1.                                                  "OwnershipError, in the invoker"
```

The write fails in the invoking process before the cell is inspected; inside a future it fails the
future, and `value` signals the `OwnershipError` in the observer (§9.3, §19.11.8). The storage
outlives its creator's interest in it (§4.14.4): a reference a child answers reads what the child
wrote.

## Compound updates

One cell access is atomic. An update that reads a cell and writes it, or writes several, is not:
invocations that update the same cell race. `Transaction atomic:` makes such an update one event
(§16.1):

```smalltalk
increment := [ Transaction atomic: [ shared at: 1 put: (shared at: 1) + 1 ] ] asSafeCallable.
```

The kernel's `SharedDictionary` updates its buckets so and takes any number of writers. A
`SharedQueue` made with `new:` takes any number on each side in the same way. One made with
`new: 16 producers: #one consumers: #one` serves one of each, without a transaction.
