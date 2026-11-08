# Example 20 — Nontransactional Level 0 suffix recovery after an ordinary effect has become irreversible

Spec: §33.6 item 20, §23.6, §23.7.1–23.7.5, §21.4, §34.3. Executable form:
`corpus/Examples-ProgrammingModel/Example20Level0SuffixRecovery.class.st` (matrix row E-33.6-20, an
`interleaving` row of stage 8 flagged `broad`; ADR-028 N.2). Its Level 0 test runs only under
`manytalk test --level0=broad --filter Example20`, under either executor; without that value it
skips. Until slice WS-D9.2 fills the example after broader Level 0's chain (slice WS-L2.1) has
merged, both tests skip with `needs WS-L2.1, WS-D9.2 (ADR-028 O)`.

## The program

A bookkeeper closes a ledger whose three entries — the balance, the deposits and the closing
statement — are shared cells, so that a teller process can deposit while the bookkeeper works:

```smalltalk
interest := self interestOn: 1000.
balance := 1000 + interest.
balanceCell at: 1 put: balance.
fee := self feeFor: balance.
deposits := depositsCell at: 1.
statementCell at: 1 put: balance + deposits - fee.
```

`interestOn:` and `feeFor:` are pure computations by loops (50 and 10 here). The program is
standard Smalltalk and says nothing of Level 0: broader Level 0 is an execution strategy under a
session flag, with no selector, pragma or annotation an application sends (ADR-028 A.6), so there
is no other form to show and nothing to desugar.

## What broader Level 0 does with it

Under `--level0=broad` both computations are candidate sends. Each runs ahead as a speculative
attempt on a helper worker, and the bookkeeper does not wait for it: it runs on as a **segment** of
its continuation (§23.1), the first from `interestOn:`'s send to `feeFor:`'s, the second after it.
A segment's stores into shared storage wait in a buffer and its reads are recorded, so nothing it
does is visible yet (ADR-028 C.2). At the first use of an attempt's result the chain of segments is
resolved in order:

1. The whole chain is validated, which publishes nothing (§23.7.1).
2. The first segment is **released**: the balance, 1050, is written — an ordinary write, from now
   on part of the bookkeeper's irrevocable prefix (§23.7.3).
3. Here the example's script lets the teller deposit 250. In another run the deposit might come
   earlier or later; this order is the one §23.7.5's normative example describes.
4. The second segment read the deposits as 0. Its release validates that read again, finds it no
   longer justified and fails (§23.7.4: validation immediately before release).
5. The second segment is **recovered** (§23.6): its read and its statement are discarded and the
   bookkeeper resumes from `feeFor:`'s send, whose result stands. The balance is not written again
   and not retracted.
6. The bookkeeper reads the deposits again — 250 — and publishes the statement, 1050 + 250 − 10 =
   1290, as ordinary execution.

```smalltalk
balanceCell at: 1.          "1050, published once"
statementCell at: 1.        "1290"
RuntimeDiagnostics levelZero.  "released and recoveredByInterference grew"
```

## The same answer without Level 0

The reference execution with the same order — the deposit after the balance's publication and
before the deposits' reading — answers the same: balance 1050, statement 1290. The example's
second test runs the program inside `RuntimeDiagnostics withoutLevelZeroDo:` with that order
scripted, under every session. Level 0 changed when the work was done, not what the program
observed: the committed projection of the run refines the reference language (§21.4), and a
recovery never repeats or retracts a write that was already published (§23.7.3).
