# Example 29 — Minimal safe failure delivery and authority return under allocator exhaustion

Spec: §33.6 item 29, §27.6.1, §27.6.4–27.6.8, §4.16.2, §4.21.8, §10.5. Executable form:
`corpus/Examples-ProgrammingModel/Example29MinimalFailureUnderExhaustion.class.st` (matrix row
E-33.6-29, a `fault-injection` row). Run it with a development binary built with the cargo feature
`fault-injection` (`cargo build --features fault-injection -p manytalk`), `manytalk test --filter
Example29`; without the feature the test skips.

## Two exhaustions

A child grows the owner's graph under an allocation lease whose tree may allocate at most 200
words (`withQuota:`, ADR-018 C.6):

```smalltalk
scope
    fork: [ :authority |
        (authority allocationNamed: #growth) allocateDuring: [
            1 to: 3 do: [ :i | parent childAt: i put: (ExampleGraphNode payload: i slots: 0) ].
            ExampleGraphNode payload: #tooLarge slots: 10000 ] ]
    under: (BorrowRequest exclusive: slots) , ((AllocationRequest into: region named: #growth) withQuota: 200)
```

The three small nodes fit; the large one does not. The refused allocation charges nothing, and the
child receives `ResourceExhausted` — an ordinary exception of the allocating process, never a fatal
error (§27.6.1: application execution resources) — and fails with it.

To deliver that failure the runtime's trusted encoder allocates a `FailureDescription`, a
Reporting-class allocation (§27.6.4). The example denies that one too:

```smalltalk
RuntimeFaultInjection failAt: #duringFailureEncoding class: #reporting operation: #failureEncode nth: 1 during: [ ... ]
```

## What must still happen

Exhaustion while reporting a failure must not lose the failure, block settlement or keep
authority (§27.6.4–27.6.8):

- **The failure is delivered as the minimal safe record.** The scope records the child's failure
  and the join delivers a `ScopeFailure` whose entry is a `#minimal` `FailureDescription`: its
  reason (`#encodingExhaustion`) and its origin (the child's pid), with no message and no class.
  The minimal record is fixed-size, so recording it cannot fail for want of memory (§27.6.4).
- **Authority returns before the outcome is delivered.** When the join's `ScopeFailure` is
  handled, the child's borrow and lease have returned: `RuntimeDiagnostics ledgerCounts`' lease
  count is back where it was (§4.16.2; ADR-018 D.3, settlement allocates nothing, §27.6.8).
- **Nothing is rolled back.** The owner reaches the three nodes the child installed before it
  failed (§4.21.8).

```smalltalk
entry := failure failures first.
entry isMinimal.            "true"
entry reason.               "#encodingExhaustion"
parent payloads.            "#(#parent 1 2 3)"
```

This example is the ordinary half of §27.6.10's row 3. Its transactional halves are conformance
tests (`Conformance-Exhaustion.ConformanceTransactionExhaustionTest`, X-27.6.10-03 and
F-34.3-184): a failure crossing the abort boundary of `Transaction atomic:` under exhaustion is
stage 5's (ADR-019 L.7), and a closed child transaction's is stage 6's — an `atomicNested:`
layer's, whose reservation is delivered in the enclosing attempt, and a transaction-compatible
collection's member's, whose aggregate entry is a minimal record while its contribution is
discarded and its grants return (ADR-020 F.5, F.6, R.3). Without the hook the test skips before
its scope opens, so nothing is admitted in an image that cannot inject.
