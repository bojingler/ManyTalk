# Example 24 — A later transactional candidate failure delayed by predecessor validation

Spec: §33.6 item 24, §20.12.1–20.12.3, §20.2, §20.5, §20.7, §20.10, §8.9. Executable form:
`corpus/Examples-ProgrammingModel/Example24FailureAwaitsPredecessor.class.st` (matrix row
E-33.6-24), two tests: the delayed failure inside a transaction, and the same invocations outside
one. Run it with `manytalk test --filter Example24`. The conformance tests of the same behaviour
are F-34.3-138's and R-20.11-01's contrasting order, in `ConformanceOrderedEstablishmentTest`
(`Conformance-ClosedChildren`); the example sits beside them.

## Two members, as §20.12.2 writes them

§20.12.2 describes a transaction-compatible collection whose first child runs long and whose
second fails at once:

```text
C0: long-running computation
C1: immediately reaches a candidate failure
```

The example is that operation, with a third invocation that is still at work when the failure
comes, inside `Transaction atomic:`:

```smalltalk
Transaction atomic: [
    [ (1 to: 3) parallelCollect: [ :i |
            Example24FailureAwaitsPredecessor invocation: i recordingIn: results ].
      #noFailure ]
        on: CollectionFailure
        do: [ :failure | failure return: failure positions asArray ] ]
```

- Invocation 1 — C0, the family's first member — sums 1 to 2000 in two halves and records the sum
  in `results`.
- Invocation 2 — C1 — rejects its input at once: `Error signal: 'invocation 2 rejects its input'`.
- Invocation 3 — C2 — is other work, which records `#otherWork` when it finishes.

Inside a transaction every invocation is a closed child transaction, and the outcomes are
established one position at a time, in logical order: C0's, then C1's, then C2's (§20.2). Later
invocations do not wait to start: they run ahead of their predecessors' establishment as
candidates (ADR-020 J.2, up to `manytalk --speculation-window` positions past the earliest
unestablished one, 16 by default). So C1 starts while C0 computes, and fails at once.

## Three events, not one

§20.12.1 asks the corpus and the diagnostics to tell three events apart, and in this operation they
happen at three different times:

| Event (§20.12.1) | What happens | What the test observes |
|---|---|---|
| Provisional detection | C1 unwinds and hands in a candidate failure while C0 still computes | `RuntimeDiagnostics attempts`: C1 `#complete`, outcome `#failed`; C0 `#running`; the family's frontier 0, no established failure |
| Outcome establishment | C0 finishes and is established; then C1's failure is validated at its logical position and established | C0's done note, then the owner's first and second `#childEstablished` |
| Structured response | the operation cancels its unfinished invocations — C2 — settles them, and delivers the aggregate | C2's cancellation note after C0's establishment, then the handler's note |

Between the first event and the second, C1's failure has no consequence. C0 is not cancelled: "C1's
physical detection of a signal does not authorize failure-derived cancellation of C0 or other
siblings" (§20.12.2). C2 goes on. No handler runs, and nothing would appear in an aggregate.

When the handler finally runs, it receives the aggregate with input position 2 and the
cancellation retained (§8.9). The test's handler answers the positions, the failures' messages and
whether a cancellation was retained:

```smalltalk
#(#(2) #('invocation 2 rejects its input') true)
```

The handler recovers, so the transaction commits. The commit publishes C0's sum, 2001000, and
nothing of C1 or C2 (§20.8): C1's contribution and C2's were discarded at their establishment.

## What the diagnostics show

While C0 is held halfway, a watcher — a task outside the transaction — reads
`RuntimeDiagnostics attempts` (ADR-020 N.1). Each member of the family has a record; the parent's
record carries the family's counts:

| Record | Field | Value |
|---|---|---|
| C1 | mode | `#candidate` — it started before C0 was established |
| C1 | member state | `#complete` — its candidate outcome is handed in, it waits for its turn |
| C1 | outcome | `#failed` — provisional until established |
| C0 | member state | `#running` |
| the family | frontier | 0 — no position established yet |
| the family | failed | 0 — no established failure |

That is provisional detection as the diagnostics tell it: a failure that has been detected, and a
family that has established nothing. The web tools' provisional-attempts view shows the same
records, C1's outcome marked *provisional*.

## The order in the trace

The checkpoint trace of one run (reference executor, seed 1), reduced to the example's notes and
the family's own arrivals (ADR-020 P):

```text
#example24C1Fails            C1 rejects its input
#childCompleted              C1's candidate failure is complete: provisional detection
#example24C2Started          C2 has started ahead too
#example24Observed           the watcher has looked, and releases C0
#example24Halfway            C0 goes on with its second half
#example24C0Done             C0 recorded its sum
#childCompleted              C0's success is complete
#childEstablished            C0 is established
#childEstablished            C1's failure is established, and the operation's cancellation derived
#childPromoted               C2, the next position, is promoted to head at its turn
#example24C2Cancelled        C2 accepts the cancellation
#childCompleted              C2's cancellation is complete
#childEstablished            C2's cancellation is established
#example24FailureDelivered   the handler receives the aggregate
```

Another seed or the parallel executor may interleave the first lines differently. What the test
asserts holds in every run: C1's failure note comes before C0's done note; C0 is never cancelled;
C2's cancellation comes after C0's establishment; and the delivery comes after C2's cancellation.

## Why the failure waits

C1 ran ahead of C0's establishment. It read nothing C0 writes, but the runtime cannot know that
until C0's outcome is known: a candidate runs under the assumption that every unestablished
predecessor succeeds without changing anything (ADR-020 C.3, §16.7.5), and its outcome counts
only once that assumption is checked against what the predecessors actually did (§20.5, §16.7).
Had C0 written something C1 read, C1's failure would have been a stale candidate failure —
discarded, and C1 run again as in §20.11's required example (R-20.11-01). So a later member's
failure "cannot become established until its required predecessor outcomes and dependencies have
been justified" (§20.12.2), and the runtime "must not publish an unjustified failure to obtain
earlier cancellation". Here C0 changes nothing C1 depends on, so C1's failure validates and is
established — after C0.

## The latency consequence

§20.12.3: neither ordinary nor transactional structured execution promises a fixed
failure-response latency, and transactional ordering adds a dependency. A later invocation's
failure is established — and answered, by the cancellation of its siblings and the delivery of the
aggregate — only once every earlier invocation's outcome is established, however long the earlier
invocation runs. Running ahead lets C1's and C2's work overlap C0's; it does not deliver C1's
failure earlier. Under `--speculation-window 0` C1 does not even start before C0 is established.

So when a transaction-compatible collection is recommended for long-running or irregular work,
this consequence comes with it. `Collection`'s class comment names the remedies:

- a program that wants an early failure response from independent work runs it outside the
  transaction, where a failure is answered as soon as it is established (next section);
- or it splits a long invocation into shorter ones, so that no single earlier invocation holds
  the response back for long;
- a program whose invocations share state that must commit together, or not at all, keeps them
  in the transaction and pays for that guarantee with this delay.

## Outside a transaction

The second test runs the same three invocations as an ordinary structured operation: C1 fails
once C0 is halfway and C2 at work, and the script releases neither of them.

```smalltalk
[ (1 to: 3) parallelCollect: [ :i |
        Example24FailureAwaitsPredecessor invocation: i recordingIn: results ].
  #noFailure ]
    on: CollectionFailure
    do: [ :failure | failure return: failure positions asArray ]
```

In an ordinary structured operation "an established child failure may trigger sibling
cancellation without waiting for earlier input positions" (§20.12.2). C1's failure is established
when C1 settles, and the operation cancels C0 halfway and C2 at work at once; only that
cancellation releases them. The handler receives the same aggregate — input position 2, the
cancellation retained — but C0's sum is never computed. The response is early, and C0's work is
lost. Nothing is rolled back either: an ordinary invocation's effects stay where it made them
([example 3](03-failure-keeps-inserted-node.md)).

| | inside `Transaction atomic:` | outside |
|---|---|---|
| C1's failure established | after C0's outcome | when C1 settles |
| C0 | finishes; its sum commits once the handler recovers | cancelled halfway |
| C2 | cancelled after C0's establishment | cancelled at once |
| the aggregate | input position 2, cancellation retained | the same |
| effects of failed and cancelled invocations | discarded | stay |

## About the schedule

The test forces the order with a `ScheduleScript`: C0 is held at `#example24Halfway` until the
watcher has looked, and C2 at `#example24C2Working` until the owner's second establishment. The
script is the test's device to make happen what a program meets by chance: whenever invocation 1
happens to run longer than invocation 2, the same three events happen in the same order, with no
script. The order needs C1 and C2 both started before C0 is established, two positions past the
frontier, so the test skips under `--speculation-window` below 2 and says so, naming the window it
needs and the session's (`ExampleCandidateCase >> skipUnlessAhead:`). The outside test does not
depend on the window and runs under every one.
