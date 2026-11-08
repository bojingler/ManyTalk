# Example 20 — Nontransactional Level 0 suffix recovery after an ordinary effect has become irreversible

Spec: §33.6 item 20, §23.6, §23.7.1–23.7.5, §21.4, §34.3. Executable form:
`corpus/Examples-ProgrammingModel/Example20Level0SuffixRecovery.class.st` (matrix row E-33.6-20, an
`interleaving` row of stage 8 flagged `broad`; ADR-028 N.2). Its Level 0 test runs only under
`manytalk test --level0=broad --filter Example20`, under either executor; without that value it
skips. The oracle's test runs in every session.

## The program

A bookkeeper closes the month on a ledger whose three entries — the balance, the deposits and the
closing statement — are shared cells, so that a teller process can deposit while the bookkeeper
works:

```smalltalk
interest := self interestOn: 1000.
balance := (balanceCell at: 1) + 200.
balanceCell at: 1 put: balance.
fee := self feeFor: 1000.
deposits := depositsCell at: 1.
statementCell at: 1 put: balance + deposits + interest - fee.
```

`interestOn:` and `feeFor:` are pure computations by loops over the month's opening amount (50 and
10 here); the balance, 1000 before, gains the month's last transfer of 200. The program is standard
Smalltalk and says nothing of Level 0: broader Level 0 is an execution strategy under a session
flag, with no selector, pragma or annotation an application sends (ADR-028 A.6), so there is no
other form to show and nothing to desugar.

## What broader Level 0 does with it

Under `--level0=broad` both computations are candidate sends. Each runs ahead as a speculative
attempt on a helper worker, and the bookkeeper does not wait for it: it runs on as a **segment** of
its continuation (§23.1), the first from `interestOn:`'s send to `feeFor:`'s, the second after it.
A segment's stores into shared storage wait in a buffer and its reads are recorded, so nothing it
does is visible yet (ADR-028 C.2). The first use of an attempt's result — the statement's sum
needs the interest — resolves the chain of segments in order:

1. The whole chain is validated, which publishes nothing (§23.7.1).
2. The first segment is **released**: the balance, 1200, is written — an ordinary write, from now
   on part of the bookkeeper's irrevocable prefix (§23.7.3).
3. Here the example's script lets the teller deposit 250. In another run the deposit might come
   earlier or later; this order is the one §23.7.5's normative example describes.
4. The second segment read the deposits as 0. Its release validates that read again, finds it no
   longer justified and fails (§23.7.4: validation immediately before release).
5. The second segment is **recovered** (§23.6): its read and its partial sum are discarded and the
   bookkeeper resumes after `feeFor:`'s send, whose result stands. The balance is not written
   again and not retracted.
6. The bookkeeper reads the deposits again — 250 — and publishes the statement, 1200 + 250 + 50 −
   10 = 1490, as ordinary execution.

```smalltalk
balanceCell at: 1.             "1200, published once"
statementCell at: 1.           "1490"
RuntimeDiagnostics levelZero.  "released and recoveredByInterference grew"
```

The program's order matters to the chain, not to its meaning: had the balance been computed from
the interest (`balance := 1000 + interest`), the addition would have used the attempt's result at
once, resolving the chain before the balance was published, and no segment would have run on past
the computation. Here the interest's first use is the statement.

## The same answer without Level 0

The reference execution with the same order — the deposit after the balance's publication and
before the deposits' reading — answers the same: balance 1200, statement 1490. The example's second
test runs the program inside `RuntimeDiagnostics withoutLevelZeroDo:` with that order scripted,
under every session. Level 0 changed when the work was done, not what the program observed: the
committed projection of the run refines the reference language (§21.4), and a recovery never repeats
or retracts a write that was already published (§23.7.3).

## The test's harness

The Level 0 test holds the bookkeeper after the first release (`#level0Published`, bound to its
role) while the teller deposits; the teller starts by a note the script orders after that release,
never by `Checkpoint await:` of a Level 0 name, which under `--level0=broad` any process's
resolution arrives at. Before each run the test installs the two computations again from their
sources, so that what an earlier seed taught Level 0's predictor does not keep them from being
candidate sends; the bookkeeper's task allocates before the program, since a process issues
attempts only once its first allocation has created its home region (ADR-022 C.1). None of this is
the program's.
