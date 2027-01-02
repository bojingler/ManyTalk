---
name: diagnostics
description: >-
  Observing a running ManyTalk image: the diagnostics tool's views (processes, workers, actors,
  waitChains, attempts, levelZero, grants, collections, system, regions, sessionActors,
  evaluations), a failed evaluation's logical stack, errors of futures, tasks and actors on the
  transcript, stopping work (timeouts, cancel_evaluation, close_workspace), collect_garbage and
  RuntimeDiagnostics in a doit, all observations that decide nothing (spec §31). Use when an
  evaluation or a test hangs or parks, actors deadlock, an unexpected error shows on the
  transcript, memory grows, or you need to see what the image is running.
---

# Observing a running image

The plugin's server is a live ManyTalk image, and besides evaluating in it you can watch it: which
processes run and what each waits for, the actors and their mailboxes, the known wait chains and
their cycles, transactions in progress, leases and structured operations, the collector and the
heap. The `diagnostics` tool answers one view per call; `transcript` shows what any process
printed or failed with; `cancel_evaluation` and `close_workspace` stop work; `collect_garbage`
asks for a collection. Everything here reads the image and changes nothing of your program —
`collect_garbage` and a cancel aside.

The loop (orient, change, evaluate, test) is `manytalk:workflow`; the constructs these views
observe — futures, tasks, scopes, actors, shared storage, transactions — are
`manytalk:concurrency`; a test that parks is also `manytalk:testing`.

## 1. The rule: an observation decides nothing

Every view's reply says so: "implementation observations (section 31): diagnostics that decide
nothing, not lifecycle facts". Pids, counts, states and steps depend on the executor, the
workers, the timing, the other workspaces, a browser tab watching the same image and the server's
own processes. So:

- **Never branch program logic on them.** A program that reads a diagnostic to decide something
  is outside the language's guarantee that a run with Level 0's speculation behaves as a reference
  run would (spec §21.6). Decide by what the program itself knows.
- **Never assert them in a test** — no exact count of processes, actors, attempts, collections or
  words. Assert the logical facts the language gives every holder: a future's `state`,
  `isCompleted`, `value`; a task's `observation awaitOutcome`; an actor reference's `state` or
  `isTerminated`; a process's `isTerminated`.
- **Use them to understand**, then fix the program: a cycle they show is a bug in the protocol
  between your actors; a growing count is something your code keeps.

```smalltalk
"Wrong: the program decides by an observation."
RuntimeDiagnostics actors size > 100 ifTrue: [ ^ self refuseWork ].
"Right: the program decides by what it knows — a count it keeps, a mailbox bound it declared."
pending size > 100 ifTrue: [ ^ self refuseWork ].
```

## 2. The views

`diagnostics` takes `view`, optionally `limit` (at most this many records, for `actors`,
`waitChains`, `grants` and `attempts`; 50 by default, up to 1 000) and `workspace`. It answers at
once, even while every workspace evaluates. With a `workspace`, `regions` and `sessionActors` are
that workspace's own, answered after the evaluation running there; without one they describe the
server's own session (no regions, the sources writer).

| View | Shows | Look when |
|---|---|---|
| `evaluations` | the evaluation each workspace (or browser tab) runs now: `pid`, `session`, `evaluator` | to cancel one (`cancel_evaluation` takes the pid), to find your evaluation's process |
| `processes` | one row per process: `pid`, `name`, `state` (runnable, running, waiting, terminal), `waitKind`, `steps`, `band`, `pool`, `workers`, `inTransaction`; the admission ledger's counts | something hangs: is it spinning or parked, and on what |
| `waitChains` | the known wait dependencies, chains of edges `{ pid, actor, waitKind, request, target, targetPid, known }`, `cycle` true where a chain returns to a process or actor on it; cycles first | a deadlock; who waits for whom |
| `actors` | every actor: `name`, `state` (accepting, closing, terminated), `activeTurn`, `queued`, `capacity`, `pendingSenders`, `turns`, `failures` | a mailbox filling, a turn that never ends, failing messages |
| `sessionActors` | with a workspace: the actors it holds a handle for — its evaluator, the sources writer, actors its evaluations answered — with `closable` and the `reason` | which actors your evaluations kept |
| `regions` | with a workspace: the owned and shared regions its evaluations answered, with registrations and grants | a region's borrows |
| `grants` | the live leases (kind, state, holder, depth, coverage, region) and structured operations (scopes, parallel collections, reductions: state, owner, unsettled members) | a borrow that does not return, a scope that does not settle |
| `attempts` | transactions in progress (state running, parked, committing, retrying; retries; read set, redo and undo sizes; families of parallel members) and Level 0's speculative attempts | a transaction that keeps retrying or parks |
| `levelZero` | Level 0's mode and counts (candidates, attempts, accepted, dropped by cause, …) | only when the image runs Level 0 |
| `workers` | the executor and its workers: total, busy, running attempts, polling, asleep, per pool | is anything running in parallel at all |
| `collections` | the collector: count, total and longest pause (ms), the words the last one left live, roots visited | pauses, memory |
| `system` | everything at once: the options in effect (executor, workers, seed, Level 0, capacities, heap ceiling, copy threads, compaction), the heap now, collections, compactions, ledger, actor counts, weak references | configuration, memory |

As the plugin starts it, the server runs with the default options — the reference executor (one
worker, so nothing runs in parallel), Level 0 disabled; `manytalk serve --mcp` runs the parallel
executor (hardware threads less one). `image_info` and `system` say what it runs with.
Every field of every view, with replies as they look: [references/views.md](references/views.md).
Read it before relying on a field you have not seen.

## 3. A failed evaluation

`evaluate` answers a failure as a tool error: the exception's text, its logical stack innermost
first, and the compiler's warnings.

```text
evaluationFailed: division by zero
  in SmallInteger >> /, line 4: aNumber isZero ifTrue: [ ^ «(ZeroDivide dividend: self) signal» ].
  in UndefinedObject >> DoIt [] in a block, line 1: { 1 } collect: [ :x | «x / 0» ]
  in Array >> collect:, line 4: 1 to: self size do: [ :index | result at: index put: «(aBlock value: (self at: index))» ].
  in UndefinedObject >> DoIt, line 1: «{ 1 } collect: [ :x | x / 0 ]»
```

Each of the ten innermost frames has the line of its source, and the expression that it was evaluating stands between « and ».

- Each frame names the **receiver's class** and the method's selector (a block's home method's,
  marked `[] in a block`); the doit itself is `UndefinedObject >> DoIt`. No values, no positions
  in the source: read the methods with `method_source` and evaluate smaller parts.
- `structuredContent` is `{ error: { tag, text, stack: [{ className, selector, isBlock }],
  warnings, transcript } }`, the frames of the server's own machinery cut off, at most 64.
- A `warning:` line from the compiler often names the cause and the fix of a failure — a block
  sent to `future` that captures a `var` temporary, say (`manytalk:concurrency`).
- Other tags: `timeout` (the evaluation passed its `timeoutSeconds`), `evaluationCancelled`
  (`cancel_evaluation`, a browser's Cancel…), and `unavailable: the session's evaluator did not
  answer: TestFailure: …` — a failed assertion signalled in an evaluation, which is not an `Error`
  and escapes the evaluator (`manytalk:testing`, section 6). The workspace goes on after each —
  unless the error has `stillRunning`: the evaluation was asked to stop and still runs (section 5),
  and `evaluatorBusy` answers what you ask of that workspace's evaluator meanwhile.

## 4. The transcript: output and errors of other processes

- Everything any process writes to `Transcript` goes into one buffer of the image (64 KiB of
  numbered pieces, the oldest dropped). `transcript` answers a page after a cursor: `since` is the
  `next` of your previous call (0 or absent for all that is kept); the reply has `text`, `next`,
  `more` (another page follows) and `dropped` (pieces lost before you read them).
- `evaluate`'s reply carries what was written meanwhile — by **any** process, another
  workspace's among them — under "Transcript meanwhile (any process):".
- **Errors of other processes land there.** An exception nobody handles in a process of its own is
  reported as that process ends, with its frames (`Class>>selector`, innermost first), even when the
  caller also observes the failure. The first line begins, by process: `A future ended with <Class>:
  <message>`, `A Task ended with …`, `A child of a task scope ended with …`, `A call of a parallel
  operation's block ended with …`, `A request to an actor ended with …`; the second line says who
  receives the error (`(the error arrives where its value is asked for)`). Such a report is no fault
  by itself: the program may handle the error there. `Unhandled <Class>: <message>` is an error
  nobody else receives: a one-way message to an actor (`send:`), which the actor's reporter reports
  a second time, by default as a line `actor '<name>': #<selector> failed: <Class>`, or the program's
  own process.

So read `transcript` whenever a background process may have failed: an evaluation that returned
normally may have left a failing child behind.

```smalltalk run
| control row |
control := Actor spawn: OrderedCollection with: (ActorSpec named: 'bag').
control reference send: #add: with: 3.
control reference send: #frobnicate.
(control reference request: #size) value.
row := RuntimeDiagnostics actors detect: [ :each | (each at: 1) = 'bag' ].
control close.
{ row at: 2. (row at: 8) > 0. control reference state }
"=> actor 'bag': #frobnicate failed: MessageNotUnderstood"
"=> #(#accepting true #terminated)"
```

The failed `send:` did not stop the actor: its row stays `accepting` with a failure counted, and
the request after it is answered. (`manytalk run` prints the Transcript on standard output and the
report, `Unhandled MessageNotUnderstood: Message not understood: frobnicate`, on standard error; in
the served image both are in the transcript.)

## 5. Stopping work

- **A limit of its own**: `evaluate` takes `timeoutSeconds` (60 by default, at most 1 500); past it
  the evaluation is cancelled and the reply is `timeout: evaluate passed its limit of N seconds
  and was cancelled; the workspace and its objects go on`. Give known long work a longer limit;
  give a doit that might not end a short one.
- **Someone else's evaluation**: the `evaluations` view lists the pid of every running evaluation
  and test run — a workspace's, a subagent's, a browser tab's; `cancel_evaluation` with that pid
  cancels it, and that call answers `evaluationCancelled`. Cancelling your own request in Claude
  Code cancels its evaluation too.
- **`close_workspace`** cancels the workspace's evaluation and closes it; its handles are gone.
- A cancel takes effect at the evaluation's next send, backward jump or wait, and its `ensure:`
  blocks run, whole: nothing cuts off a cleanup that has begun. An evaluation that has not ended 5 s
  after its cancel is answered without its end: `timeout` or `evaluationCancelled` with
  `stillRunning`, the process that goes on. Until it ends the workspace refuses `evaluate`,
  `inspect`, `release` and `run_tests` with `evaluatorBusy`: go on in another workspace, and close
  this one if it never ends. A second `cancel_evaluation`, of the process that goes on, always
  answers `cancelled: false`: it asks once more and does not wait. It has no effect on a cleanup,
  and soon ends an evaluation that goes on for the other reason: a cleanup failed inside a task
  scope, a parallel collection or a transaction, and the evaluation handled that one's failure. Its
  process ends with the image at the latest. A cleanup that fails after the cancel is told in the
  error's `failure`.

**What a cancel leaves behind.** The evaluation's own process ends; its children end only if they
are structured or cancelled by the evaluation's own cleanup:

| Started by the evaluation as | After a timeout or a cancel |
|---|---|
| a fork of `TaskScope run: [ :scope | … ]` | cancelled and settled by the scope's exit |
| `Task execute: […]`, cancelled in an `ensure:` | cancelled |
| an actor, closed through its control in an `ensure:` | closed, its running turn cancelled |
| a plain `[…] future` | **keeps running or waiting** — after `close_workspace` too, until the server stops |
| an actor not closed | keeps its state and its turns |

A `Future` grants no cancellation, and an actor may be closed only by the process that spawned it
or by the actor itself — not by a later evaluation (`sessionActors` says why for each). So write a
doit that might not finish so that its cleanup is its own (`Echo`, an actor behaviour whose turns
ask another actor and wait, is in [references/views.md](references/views.md)):

```smalltalk
| a b |
a := Actor spawn: Echo with: (ActorSpec named: 'A').
b := Actor spawn: Echo with: (ActorSpec named: 'B').
[ (a reference request: #relay: with: b reference) value ] ensure: [ a close. b close ]
```

A leftover that cannot be reached any more stays until the server is reconnected in `/mcp`, which
builds a fresh image from the files.

## 6. Memory

- `system`'s `heap` has the words the last collection left live (`liveWords`, 0 before the first
  collection), the threshold of the next one, the carved and touched words, the pauses; one word
  is 8 bytes.
- `collect_garbage` runs one collection now and answers `{ collections, compacting, compacted,
  pauseMillis, before, after }`, `before` and `after` each `{ liveWords, carvedWords,
  touchedWords, thresholdWords, sideTableWords }`; `compacting: true` compacts the heap in place
  and gives memory back to the system.
- **Is memory growing?** `collect_garbage`, note `after.liveWords`, repeat the work, collect again.
  What survives collections is reachable from somewhere: a workspace's handles (up to 64 per
  workspace: `release` them, or `close_workspace`), the regions and actors a workspace keeps (up
  to 16 each), a class variable or global your code fills, a leftover process or actor (section
  5), a cache. An idle actor nothing refers to any more is reclaimed by a collection (`actors`'
  `reclaimed`).

## 7. `RuntimeDiagnostics` in a doit

Most views are built from class-side messages of `RuntimeDiagnostics`, which a doit may send too:
`processes`, `actors`, `waitChains`, `workers`, `leases`, `scopes`, `attempts`, `levelZero`,
`levelZeroMode`, `collections`, `heap`, `seed`, `ownerOf:`, `collectGarbage` and more. They answer
read-only Arrays by position rather than JSON. The same §31 rule holds: read them, print them,
never decide by them. Read [references/runtime-diagnostics.md](references/runtime-diagnostics.md)
for the records' layouts before indexing into one.

What the session runs with: `RuntimeDiagnostics workers first` answers the executor, `#reference` in
the plugin's server and under `manytalk test`, `#parallel` under `manytalk run` and `serve`. Level 0's
mode and the seed (under `#parallel` a mere label):

```smalltalk run
{ RuntimeDiagnostics levelZeroMode. RuntimeDiagnostics seed }
"=> #(#disabled 1)"
```

Two processes waiting on each other's work, seen through `processes` and `waitChains`: the waiter
waits on a future (a known edge to the sleeper's pid), the sleeper on a sleep (an edge the runtime
cannot follow, `known` false, which ends the chain). The doit looks until both wait, yielding
between looks, so that nothing depends on how long a step takes:

```smalltalk run
| sleeper waiter var rows chain |
sleeper := [ Processor activeProcess name: 'sleeper'. SystemClock sleepMillis: 2000. 1 ] future.
waiter := [ Processor activeProcess name: 'waiter'. sleeper value + 1 ] future.
rows := #().
[ rows := RuntimeDiagnostics processes
      select: [ :row | #('sleeper' 'waiter') includes: (row at: 2) ].
  (rows count: [ :row | (row at: 4) = #waiting ]) < 2 ] whileTrue: [ Processor yield ].
chain := RuntimeDiagnostics waitChains first.
{ rows collect: [ :row | { row at: 2. row at: 4. row at: 5 } ].
  chain first collect: [ :edge | { edge at: 3. edge at: 7 } ].
  chain last.
  waiter value }
"=> #(#(#('sleeper' #waiting #sleep) #('waiter' #waiting #future)) #(#(#future true) #(#sleep false)) false 2)"
```

Naming a process (`Processor activeProcess name: '…'`) is what makes its row findable: name the
processes you start while you investigate. In a live image there are more rows and chains (the
server's, the workspaces'); pick yours by name, never by position.

## 8. When something goes wrong

| What you see | Look at | What it means, and what to do |
|---|---|---|
| an evaluation does not return | `evaluations`, `processes` | Its process `runnable` with `steps` climbing between two looks: a loop — cancel it (`cancel_evaluation`) or let `timeoutSeconds` end it, and fix the loop. `waiting` with a `waitKind` (`future`, `scope`, `checkpoint`, `sleep`, `access`, …): parked — follow `waitChains` from its pid to what it waits for. |
| a deadlock between actors | `waitChains`, `actors` | A chain with `cycle` true: each actor's turn waits for a request to the next while holding its own turn, so the request queued for it never starts. The runtime names the cycle but does not resolve it. End it by cancelling the evaluation whose cleanup closes the actors; fix the protocol (answer without waiting on the caller, or send one-way). [references/views.md](references/views.md) shows a cycle. |
| a test parks | `run_tests` with a short `timeoutSeconds`; meanwhile `processes`, `waitChains`, `grants` | The chain runs from the workspace's evaluator (`future`) to the test's task (`scope`) to the test's own process and what it waits on; a `TestRunner watchdog` sleeps beside it. Fix the missing answer; under `manytalk test` the same test is a `deadlock` error (`manytalk:testing`). |
| an error on the transcript nobody asked for | `transcript` | A child of an earlier evaluation or an actor's turn failed: its report names the class and frames. Handle the failure where the child runs, or observe it with `value`. |
| a process still there after a cancel | `processes` | A plain future or an unclosed actor (section 5): it stays until the server is reconnected; start children structured next time. |
| memory grows | `system`, `collect_garbage` | Section 6: compare `after.liveWords` across collections, then find what holds the objects. |
| Level 0 counts unexpected | `levelZero`, `system` | Under the plugin's defaults the mode is `disabled` and every count 0. Under `--level0` the counts vary with workers, timing and what the predictor learned (reset before each test): never compare them across runs. The answers do not change with Level 0; only the time does. |
| a transaction keeps retrying | `attempts` | Its `retries` climbing: other processes keep changing what it reads. Shrink the transaction or what it shares (`manytalk:concurrency`). |
| `unavailable: … did not answer` | the message after it | A failed assertion or a skip (`TestFailure`, `TestSkipped`: not `Error`s) escaped the evaluation: section 3. |
