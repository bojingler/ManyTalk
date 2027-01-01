# The diagnostics views, field by field

Every `diagnostics` reply is `{ view, observation, records }`: the view's name, the label
"implementation observations (section 31): diagnostics that decide nothing, not lifecycle facts",
and the records below. Records are read generically: a field a later runtime adds appears under its
own name (or `field<n>`), so expect more keys than listed here, never fewer. Pids are the image's
process numbers, the same in every view, and nothing else: no worker, address or object is ever
exposed. Read this when a view's field is unfamiliar, or to compare a reply with the shapes below.

## `evaluations`

`{ evaluations: [{ pid, session, evaluator, own }] }` — one entry per evaluation (or test run)
running now in a workspace or a browser tab: the pid of the evaluator's current turn, which
`cancel_evaluation` takes; the session's number; the evaluator's name, `session <n> evaluations`;
`own` whether it is the asking session's (always false through MCP). An idle workspace has no
entry.

## `processes`

`{ processes: [ row ], ledger }`, a row per process the scheduler knows:

| Field | Meaning |
|---|---|
| `pid` | the process number |
| `name` | its name, or null (`Processor activeProcess name: 'reader'` sets it) |
| `state` | `runnable` (ready, or spinning), `running` (on a worker now), `waiting`, `terminal` |
| `waitKind` | what a waiting process waits on: `future` (a value or an outcome), `scope` (a task scope's children), `checkpoint`, `sleep`, `service` (a socket read or accept), `access` (a shared-storage access a borrow suspends), `turn` (a parallel member awaiting its turn in a transaction), `offer` (a supervised child whose restart offer nobody has answered yet), `level0` (its own speculative attempt), … |
| `steps` | interpreter steps so far: compare two looks to tell a loop from a park |
| `band` | priority band, 0 low, 1 normal, 2 high |
| `pool` | `default`, or `secondary` for work started on the secondary pool |
| `inTransaction` | it runs a transaction (inside an attempt or at its retry point) |
| `workers`, `workerParts` | workers active for it now: running it, its speculative attempts, its structured operations' members |
| `localWords`, `localFreezes` | under `--low-latency` its young-space chunk words and freezes; null without it |

`ledger` counts the admission ledger: live children and their capacity, transfer endpoints (ready,
pending, abandoned), discarded units, regions, shared storages.

Rows you will see in the served image: the endpoint's own process (name null, `running` while it
answers you); a workspace's front process, `session <n> mcp <name>`, `waiting` on `sleep` between
calls; its evaluator's turn, `session <n> evaluations`, while an evaluation or a test run runs; a
turn of every busy actor, named after the actor; during `run_tests` a `TestRunner watchdog <n>`;
and every process your code started — named if you named it.

## `waitChains`

`{ total, cycles, chains: [{ cycle, edges: [ edge ] }] }`, at most `limit` chains, the cycles
first. An edge is one waiting process:

| Field | Meaning |
|---|---|
| `pid` | the waiting process |
| `actor` | the actor whose turn it runs, or null |
| `waitKind` | as in `processes` |
| `request` | for a wait on an actor's answer: `active` (the target's turn runs it), `queued` (it waits in the mailbox), `pending` (the sender waits for mailbox room) |
| `target` | the actor waited on, or null |
| `targetPid` | the process the wait depends on, or null |
| `known` | false for a dependency the runtime cannot follow — a sleep, a service, a checkpoint, a lease — which ends its chain |

A waiting shared-storage access (`access`) is a known edge to a process holding a grant that
suspends it, or to the access queued ahead of it. A `cycle` true chain returns to a process or
actor already on it: a logical deadlock, named, never resolved by the runtime.

A test parked in `run_tests` (it awaits a checkpoint nobody reaches):

```text
{ cycle: false, edges: [
  { pid: 11, actor: "session 1 evaluations", waitKind: "future", targetPid: 24, known: true },
  { pid: 24, actor: null, waitKind: "scope", targetPid: 25, known: true },
  { pid: 25, actor: null, waitKind: "checkpoint", targetPid: null, known: false } ] }
```

The evaluator waits on the test's task (24), the task on its scope's child (25), the test's own
process on a checkpoint: there the chain ends, and there is the bug.

### A wait cycle between two actors

```tonel
"An actor behaviour whose turns ask another actor and wait for its answer."
Class {
	#name : #Echo,
	#superclass : #IdentityObject,
	#category : 'Shapes'
}

{ #category : #messages }
Echo >> hello [
	^ #hello
]

{ #category : #messages }
Echo >> callBack: aReference [
	"Ask aReference for hello and wait for its answer."
	^ (aReference request: #hello) value
]

{ #category : #messages }
Echo >> relay: aReference [
	"Ask aReference to call this actor back, and wait: a cycle, since this actor's turn is busy."
	^ (aReference request: #callBack: with: Actor current) value
]
```

Evaluated with a limit, the cleanup its own:

```smalltalk
| a b |
a := Actor spawn: Echo with: (ActorSpec named: 'A').
b := Actor spawn: Echo with: (ActorSpec named: 'B').
[ (a reference request: #relay: with: b reference) value ] ensure: [ a close. b close ]
```

While it hangs, `waitChains` answers:

```text
{ cycles: 1, chains: [ { cycle: true, edges: [
  { pid: 22, actor: "session 1 evaluations", waitKind: "future", request: "active", target: "A", targetPid: 25 },
  { pid: 25, actor: "A", waitKind: "future", request: "active", target: "B", targetPid: 26 },
  { pid: 26, actor: "B", waitKind: "future", request: "queued", target: "A", targetPid: 25 } ] } ] }
```

A's turn waits for B's answer; B's turn waits for an answer from A, whose request is `queued`
behind A's own busy turn — and `actors` shows A with `queued: 1`. When the evaluation's limit
ends it, its `ensure:` closes both actors (their turns cancelled) and the cycle is gone. The fix is
in the protocol: B should answer without asking its caller back, or ask it one-way (`send:`).

## `actors`

`{ total, terminated, reclaimed, capacity, actors: [ row ] }`, at most `limit` rows, the live
actors first, each group in spawn order. `total` and `terminated` count the actors whose records
exist, `reclaimed` the terminated (or idle and unreachable) actors whose records were reclaimed,
`capacity` how many may exist at once. A row:

| Field | Meaning |
|---|---|
| `name` | the name its spec gave (`ActorSpec named: 'bag'`), or null |
| `state` | `accepting`, `closing` (its running turn settles), `terminated` |
| `activeTurn` | the pid of the turn it runs now, or null when idle |
| `queued` | messages accepted whose turns have not started |
| `capacity` | the mailbox capacity (1 024 by default), null for an unbounded mailbox |
| `pendingSenders` | senders waiting for room in a full mailbox (admission `#wait`) |
| `turns`, `failures` | turns run so far, and failed one-way messages |
| `referenceHash` | the identity hash of its reference: tells two actors of one name apart |

The image's own services are actors too (the Transcript, the package manager, the sources writer,
…), and each workspace's evaluator is one, `session <n> evaluations`.

## `sessionActors` (with a workspace)

`{ kept, limit, actors: [{ ref, name, role, state, turn, control, closable, reason }] }`: the
workspace's evaluator (`role` evaluator), the sources writer (`sourcesWriter`) and the actors its
evaluations answered (`kept`, at most 16, the oldest dropped): `turn` the pid of the turn it runs
now, `control` whether the workspace holds its control, `closable` and `reason` why not — an
actor an earlier evaluation spawned may be closed only by that evaluation or by its own turns.

## `regions` (with a workspace)

`{ kept, limit, regions }`: the regions the workspace's evaluations answered (`OwnedRegion create`,
`SharedRegion create`), at most 16, newest first. An owned region: `{ id, kind: "owned", sealed,
owner, registrations, grants }`; a shared one: `{ id, kind: "shared", sealed, managed,
registrations, grants }`. `registrations` are `{ kind (subregion, range, union), valid, first,
length, target, parts }`, `grants` the ordinary grants lent from it now, `{ mode, footprintKind,
holderPid, state }`. A region that now belongs to another domain, or a shared one managed
elsewhere, shows no registrations or grants. Transactions' grants are not here: see `attempts`
and `grants`.

## `grants`

`{ leases, scopes, ledger }` across the whole image, at most `limit` records of each kind:

- `leases`: `{ total, byKind, byClass, byState, byCoverage, byDepth, maxDepth, records }`, a
  record `{ kind (exclusive, readOnly, allocation), class (ordinary, transactionLocal), state
  (active, returning, returned), holderPid, holderName, depth, coverage (subtree, range, union,
  fresh, sharedStorage), transaction, regionKind, regionId }`, the active leases first;
- `scopes`: `{ total, byKind, byState, unsettled, records }`, a record `{ kind (scope, collect,
  do, collectTransfer, fixedTree, associative), state (open, settling, settled, exited),
  ownerPid, ownerName, positions, unsettled, cancelled }`, the open ones first;
- `ledger`: `{ regions, leases, leasesCapacity, scopes, aggregatesCapacity, temporaryFootprints, offerChannels, offers }`.

A scope `settling` with `unsettled: 1` is waiting for a child that does not end.

## `attempts`

`{ total, byState, retries, families, members, byMember, level0, level0ByState, attempts }`:
every transaction in progress and every member of a parallel operation inside one, plus Level 0's
live speculative attempts, tallied apart. A record: `{ pid, name, retries, state, waitKind, reads,
redo, undo, grants, layers, parent, position, mode, member, outcome, reexecutions, family, depth }`
— `state` running, parked (with its `waitKind`), committing or retrying; `retries` the attempts
discarded so far; `reads`, `redo`, `undo` the sizes of the read set, redo buffer and undo log;
`layers` its open nested layers; for a member its `parent`, `position`, `mode` (head, candidate),
`member` state and provisional `outcome`; a parent's `family` summarises its members. A Level 0
attempt adds `kind: "level0"`, `class`, `selector`, `slot`. Counts and pids only, never contents.

## `levelZero`

`{ mode, candidates, attempts, accepted, dropped, droppedByGuard, droppedByException,
droppedByEpoch, droppedByCancellation, droppedByPressure, helped, waited, rewinds, suppressed,
liveAttempts, … }` and, for broader Level 0, the chain's counts (`segments`, `released`,
`recovered` by cause, `storesLogged`, `sharedReads`, `sharedWrites`, …). `mode` is `disabled`
(every count 0), `restricted` (`--level0`) or `broad` (`--level0=broad`).

## `workers`

`{ executor, total, busy, attempts, spinning, sleeping, pools: [{ pool, workers, busy, attempts,
spinning, sleeping }] }`: `reference` (one worker, every decision from the seed) or `parallel`;
the workers running a process or an attempt now, those running an attempt, those polling for work
and those asleep. Numbers only, never which worker runs what.

## `collections`

`{ count, totalMillis, maxMillis, lastLiveWords, lastRootsVisited, byThreshold, byRequest, byIdle,
bySave, byBackstop, byLocalSpaceFull, byLayoutChange, pausesBelow1Ms, pauses1To10Ms,
pauses10To50Ms, pauses50To100Ms, pausesFrom100Ms }`: the collections so far, the total and the longest pause in
milliseconds, the words the last one left live, the root slots it visited, and the collections by
what asked for them — the heap's threshold, a request, the idle trigger, a save, the idle trigger's
memory backstop, the young space's space 3 full under `--low-latency`, a change of a class's
variables, which the objects that exist get in a collection — and by their pause, each set summing to
`count`.

## `system`

`{ wordBytes, options, heap, collections, compactions, copyThreads, ledger, actors,
weakReferences, levelZero, localSpace, triggers, pauses, idleTrigger, transactions, jit, tunables }`:

- `options`: what the image runs with — `executor`, `workers`, `pools`, `secondaryPool`, `seed`,
  `levelZero`, `speculationWindow`, `ledgerCapacities`, `mailboxCapacity`, `ceilingWords` (the heap
  limit) or `fixedWords`, `copyThreads`, `breakEvenWords`, `knee`, `countedUp`, `placement`,
  `compaction`;
- `heap`: `liveWords`, `thresholdWords`, `carvedWords`, `touchedWords`, `sideTableWords`,
  `switched`, `collections`, `lastMillis`, `maxMillis`, `totalMillis`, `elapsedMillis`,
  `pauseShare` (the share of the session's time spent in pauses), `compactions` and their pauses,
  `switches`, and since slice WS-LS2 `lowSpace` (`normal`, `low` or `critical`; ADR-032 E.11),
  `lowSpaceEpisodes`, `lowSpaceCriticals` and `lowestRoomWords` (the least room of the last
  episode);
- `actors`: `{ existing, reclaimed, capacity }`; `weakReferences`: `{ cleared, ephemeronsCleared,
  symbolsDropped, actorsCollected }`; `levelZero`: the `levelZero` view's record, null when
  disabled;
- `localSpace`: `{ on }` alone without `--low-latency`; with it `{ on, inForce, words, freezes,
  collections, escapes, now, stops, topRows, checks }`, the young space's counters grouped (the
  footprint bound's freezes, `freezes.footprint`, its fragmentation pressure);
- `triggers`: `{ threshold, requested, idle, save, backstop, localSpaceFull, layoutChange }` and `pauses`:
  `{ below1Ms, from1To10Ms, from10To50Ms, from50To100Ms, from100Ms, hiccups }` (`hiccups` those of
  50 ms and more): the collections by what asked for them and by their pause;
- `idleTrigger`: `RuntimeDiagnostics idleTrigger`'s record under its names;
- `transactions`: `{ commits, retries, conflicts, waits, aborts, abortsByException,
  abortsByCancellation, abortsByExhaustion }`, the session's totals;
- `jit`: `{ setting, entries, compiled, compiledBytes, usedBytes, budgetBytes, limitBytes, flushes,
  grows, full, exits }`, `exits` an array of `{ cause, count }` under `MANYTALK_JIT_STATS` and null
  otherwise;
- `tunables`: the two collector settings a browser's System view may change.
