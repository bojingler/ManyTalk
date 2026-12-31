# Example 25 — Ordered aggregation with schedule-dependent failure membership

Spec: §33.6 item 25, §20.12.4, §20.7, §8.9, §27.6.6. Executable form:
`corpus/Examples-ProgrammingModel/Example25ScheduleDependentFailures.class.st` (matrix row
E-33.6-25), two tests, one per schedule. Run it with `manytalk test --filter Example25`. The
conformance tests of the same behaviour are F-34.3-139's, in `ConformanceOrderedEstablishmentTest`
(`Conformance-ClosedChildren`); the example sits beside them.

## The batch

Four records are checked by a transaction-compatible `parallelCollect:` inside
`Transaction atomic:`. Records 2 and 4 are invalid: their checks signal an error naming the record.
The handler answers what the operation's `CollectionFailure` reports — the input positions of the
established failures, their messages, and whether a cancellation was retained:

```smalltalk
Transaction atomic: [
    [ (1 to: 4) parallelCollect: [ :i | Example25ScheduleDependentFailures check: i ].
      #allValid ]
        on: CollectionFailure
        do: [ :failure |
            failure return: {
                failure positions asArray.
                (failure failures collect: [ :each | each messageText ]) asArray.
                failure cancellation notNil } ] ]
```

Inside a transaction every check is a closed child transaction, established one position at a
time in input order (§20.2), and a later check may run ahead of the earlier ones' establishment as
a candidate (ADR-020 J.2). Once record 2's failure is established, the operation answers it: it
cancels the checks that are still unfinished (§20.7), settles every check, and delivers the
aggregate, which the handler recovers from. A check that has already completed is not cancelled
retroactively: it is established with its own outcome (§20.7, ADR-020 E.4).

## Two schedules, two reports

The same code over the same records, under two schedules.

**Record 4's check finishes first.** Record 2's check is slow — the script holds it until the
three other checks have completed. Record 4's check finds its record invalid before record 2's
does: its failure is detected first. When record 2's failure is established, no check is
unfinished, so nothing is cancelled, and record 4's completed failure is established in its turn.
The handler answers:

```smalltalk
#(#(2 4) #('record 2 is invalid' 'record 4 is invalid') false)
```

**The response reaches record 4's check first.** Record 4's check has started, but it is still at
work — the script holds it there — when record 2's failure is established. The failure's response
reaches it first: it accepts the cancellation before it finds its record invalid, and its failure
never exists. The handler answers:

```smalltalk
#(#(2) #('record 2 is invalid') true)
```

The traces of the two runs (reference executor, seed 1), reduced to the example's notes and the
family's own arrivals (ADR-020 P), show where they part:

```text
first schedule                          second schedule
#childCompleted      record 1 valid      #childCompleted      record 1 valid
#childEstablished                        #childEstablished
#childPromoted       record 2's turn     #childPromoted       record 2's turn
#childCompleted      record 3 valid      #childCompleted      record 3 valid
#example25Record4Started                 #example25Record4Started
#example25Record4Checking                #example25Record2Checking
#example25Record4Fails                   #example25Record2Fails
#childCompleted      record 4 failed     #childCompleted      record 2 failed
#example25Record2Checking                #childEstablished    record 2's failure
#example25Record2Fails                   #childEstablished    record 3's success
#childCompleted      record 2 failed     #childPromoted       record 4's turn
#childEstablished    record 2's failure  #example25Record4Cancelled
#childEstablished    record 3's success  #childCompleted      record 4 cancelled
#childEstablished    record 4's failure  #childEstablished    record 4's cancellation
```

A check that started ahead and is still running when its turn comes is promoted to head
(`#childPromoted`): its view is validated against its predecessors' outcomes, and it goes on.

## The order is the aggregate's; the set is the schedule's

Both reports list the established failures by input position: the aggregate orders its entries by
position (ADR-020 H.4) and keeps the earliest 16 in that order, counting the rest (§27.6.6). In
the first schedule record 4's failure was detected first, and the report still lists record 2's
first. Aggregation order decides how the established failures are presented (§20.12.4).

It does not decide which failures exist. That is decided by the schedule — which checks reach
their failure before the response to an earlier failure reaches them, and when that cancellation
is delivered. §20.12.4 lists what another child may do under different permitted schedules:

- establish failure — record 4 in the first schedule;
- accept cancellation before reaching its failure — record 4 in the second;
- establish success — record 3, which is valid, whenever its check completes before the response;
  still at work then, it is cancelled instead;
- produce a candidate failure that is later discarded — a check that ran ahead on a view its
  predecessors' outcomes then contradict is discarded and runs again, as in §20.11's required
  example (R-20.11-01; [example 24](24-failure-awaits-predecessor.md) says why a later failure
  must wait for that check).

The window is part of the schedule too. Under `--speculation-window 0` or `1`, record 4's check
cannot start before record 2's failure is established, and a position not yet started when a
failure is established settles cancelled without running (ADR-020 E.4): the report is the second
schedule's.

So "sorted aggregation does not imply a deterministic set or count of failures" (§20.12.4). The
same holds outside a transaction: an ordinary operation's failure response is earlier, but which
siblings reach their failure before it is a matter of the schedule there too.

## When every failure matters

A program that must report every invalid record does not read the aggregate as that list. The
aggregate is the operation's failure outcome: it holds the failures that were established — those
of the invocations that reached their failure before the response to the first one reached them —
and keeps at most 16 of them. To check every record, let each invocation answer its verdict as
data and decide on the collected verdicts:

```smalltalk
verdicts := Transaction atomic: [
    ((1 to: 4) parallelCollect: [ :i |
        (#(2 4) includes: i) ifTrue: [ #invalid ] ifFalse: [ #valid ] ]) asArray ].
"#(#valid #invalid #valid #invalid)"
```

No invocation fails, so none is cancelled, and the verdicts are the same under every schedule.

## About the schedules

The tests force the two orders with `ScheduleScript`s — the device a test uses to make happen what
a program meets by chance, when one check happens to be faster or slower than another. In the
first, record 2's check is held at `#example25Record2Checking` until three `#childCompleted`
arrivals; in the second, until record 4's check has started and is held at
`#example25Record4Checking` — a watcher task waits until it sees the check waiting there —, where
it stays until the owner's second `#childEstablished`, record 2's establishment. A program meets
either order with no script. Both orders need record 4's check run
ahead of record 2's establishment, two positions past it, so the tests skip under
`--speculation-window` below 2 and say so, naming the window they need and the session's
(`ExampleCandidateCase >> skipUnlessAhead:`).
