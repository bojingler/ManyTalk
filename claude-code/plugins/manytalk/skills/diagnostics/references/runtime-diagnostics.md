# `RuntimeDiagnostics` from a doit

`RuntimeDiagnostics` is the image's diagnostics namespace (spec §31): class-side messages only, no
instances. Everything it answers is an implementation observation, outside the logical lifecycle
protocol and outside the guarantee that a run with Level 0's speculation behaves as a reference run
would: evaluate it to look, print it, never let a program decide by it, never assert it in a test.
Read this before indexing into one of its records in an `evaluate` doit.

The records are read-only Arrays, read by position (`row at: 2`); a later runtime may append
elements but keeps the positions below. The `diagnostics` tool renders the same records as JSON
with these names ([views.md](views.md)).

## The readings

| Message | Answers |
|---|---|
| `processes` | a row per process: `{ pid. name. band. state. waitKind. steps. pool. inTransaction. workers. workerParts. localWords. localFreezes }`, states and wait kinds as Symbols (`#waiting`, `#future`); the last two the process's young-space words and freezes under `--low-latency`, `nil` without it |
| `waitChains` | the known chains, each `{ edges. cycle }`, an edge `{ pid. actor. waitKind. request. target. targetPid. known }` |
| `actors` | a row per actor that exists, in spawn order: `{ name. state. activeTurn. queued. capacity. pendingSenders. turns. failures. referenceHash }` |
| `actorCounts` | `{ existing. reclaimed. capacity }` |
| `workers` | `{ executor. total. busy. attempts. spinning. sleeping. pools }`, a pool `{ pool. workers. busy. attempts. spinning. sleeping }` |
| `leases` | a row per live lease: `{ kind. class. state. holderPid. depth. coverage. transaction. regionKind. regionId }` |
| `scopes` | a row per live task scope, parallel collection or reduction: `{ kind. state. ownerPid. positions. unsettled. cancelled }` |
| `attempts`, `attempts: aLimit` | a record per transaction in progress and parallel member inside one, then Level 0's attempts: `{ pid. name. retries. state. waitKind. reads. redo. undo. grants. layers. parent. position. mode. member. outcome. reexecutions. family }` (a Level 0 attempt goes on `{ … kind. class. selector. slot }`) |
| `ledgerCounts` | seventeen Integers: `{ children. childrenCapacity. endpoints. endpointsCapacity. pendingEndpoints. readyEndpoints. abandonedEndpoints. discardedUnits. regions. sharedStorages. leases. leasesCapacity. scopes. aggregatesCapacity. temporaryFootprints. offerChannels. offers }` |
| `levelZeroMode` | `#disabled`, `#restricted` or `#broad` |
| `levelZero` | `{ mode. candidates. attempts. accepted. dropped. … }`, every count 0 when disabled |
| `speculationWindow` | how far parallel members inside a transaction may run ahead (16 by default) |
| `seed` | the scheduler's seed: every decision of the reference executor, a mere label under the parallel one |
| `collections` | `{ count. totalMillis. maxMillis. lastLiveWords. lastRootsVisited. byThreshold. byRequest. byIdle. bySave. byBackstop. byLocalSpaceFull. byLayoutChange. pausesBelow1Ms. pauses1To10Ms. pauses10To50Ms. pauses50To100Ms. pausesFrom100Ms }`: the collections by what asked for them (the heap's threshold, a request, the idle trigger, a save, the idle trigger's memory backstop, the young space's space 3 full, a change of a class's variables) and by their pause, each set summing to `count` |
| `idleTrigger` | `{ on. collections. waits. backstops. backstopWaits. unworthy. unfit. pendingTurns. deferred. lastPredictedMicros. lastMicros. longestPredictedMicros. longestMicros }`: a quiet image's collections (on under `serve` and `mcp`), the quiet gaps declined by reason, the last and the longest predicted pause against the actual one |
| `localSpace` | the young space's counters under `--low-latency` (`on` false and every count 0 without it): what is in force, the words local and global by reason, the freezes by cause, the local collections, the escapes, the stops; long — read it through the `system` view |
| `transactions` | `{ commits. retries. conflicts. waits. aborts. abortsByException. abortsByCancellation. abortsByExhaustion }`: the session's transactions committed, retried (a conflict, or a wait for a grant), aborted by cause; `attempts` lists the live ones |
| `jit` | `{ setting. entries. compiled. compiledBytes. usedBytes. budgetBytes. limitBytes. flushes. grows. full. exits }`: `#off`, `#on` or `#stress`, the compiled code against the region's size and its limit, its flushes and growths; `exits` the exits to the interpreter by cause, `{ cause. count }` each, only under `MANYTALK_JIT_STATS`, else `nil` |
| `heap` | `{ ceilingWords. fixedWords. thresholdWords. carvedWords. touchedWords. lastMillis. elapsedMillis. copyThreads. breakEvenWords. switched. copyThreadsMaximum }` |
| `compactions` | `{ compactions. lastMillis. maxMillis. lastLiveWords. lastMovedWords. densePrefixWords. lastThreads. setting. switches. sideTableWords }` |
| `weakReferences` | `{ cleared. ephemeronsCleared. symbolsDropped. actorsCollected }` |
| `ownerOf: anObject` | `{ domain. pid. actor. referenceFree }`: `domain` `#value` (no owner), `#process` (with its pid), `#actor`, `#shared`, `#image`, `#runtime` (classes, methods, protocol objects), `#readOnly` (a read-only `Array`), `#escrow`, `#discarded`, `#retired`; what `inspect` shows as the owner |
| `checkpointTrace` | the checkpoint names passed since the last script install, the runtime's own among them |
| `codeModificationEpoch` | a number that advances with every method installed or removed |
| `isSealed: aClassOrSymbol` | whether a class's class side, or the global a Symbol names, is read-only to ordinary code |

## The controls

- `collectGarbage` runs a collection now and answers the collections so far;
  `collectGarbageCompacting` compacts the heap in place and gives memory back; `collect_garbage`
  is the same through MCP.
- `copyThreads:` and `compactionSetting:` change the collector's settings for the whole session,
  process-wide and not undone: the administrator's knobs, not an application's.
- `resetLevelZeroPredictor` and `withoutLevelZeroDo:` steer Level 0's candidacy; both runners use
  the first between tests. An application has no use for either.

## Examples

Who owns what: values have no owner, an array literal among them, a fresh collection is the
evaluating process's, a read-only copy is nobody's to change, a class belongs to the runtime.

```smalltalk run
{ (RuntimeDiagnostics ownerOf: 3) first.
  (RuntimeDiagnostics ownerOf: #(1 2)) first.
  (RuntimeDiagnostics ownerOf: OrderedCollection new) first.
  (RuntimeDiagnostics ownerOf: { 1. 2 } asReadOnlyCopy) first.
  (RuntimeDiagnostics ownerOf: OrderedCollection) first }
"=> #(#value #value #process #readOnly #runtime)"
```

An object owned by a process cannot cross to another process; a `BoundaryViolation` names the
object, and `ownerOf:` tells you which domain it is in (`manytalk:concurrency`).

A requested collection moves the collector's count; read it as a Boolean, never as a number to
expect:

```smalltalk run
| before |
before := RuntimeDiagnostics collections first.
RuntimeDiagnostics collectGarbage.
RuntimeDiagnostics collections first > before
"=> true"
```

Finding your own processes among the image's, by the names you gave them:

```smalltalk
| mine |
mine := RuntimeDiagnostics processes select: [ :row | (row at: 2) notNil and: [ (row at: 2) beginsWith: 'import ' ] ].
mine collect: [ :row | { row at: 1. row at: 2. row at: 4. row at: 5. row at: 6 } ]
```

(pid, name, state, wait kind, steps: evaluate it twice — `steps` that grow on a `runnable` row
mean a loop, a `waiting` row with the same steps a park.)
