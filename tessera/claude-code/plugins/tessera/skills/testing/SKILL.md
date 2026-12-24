---
name: testing
description: >-
  Testing a ManyTalk application on TESSERA under faults, at four levels: one home in one image (a
  deployment like TesseraExampleDeployment: requests, retries, receipts, the outbox); a simulated
  group of three (TesseraGroupCase and TesseraWorld: submit:at:, deliver:operation:at:after:,
  runFor:, fault: with crash, restart, partition, heal, corrupt and rebuild, arm:at: crash points,
  digests, historyLines, a seed; the outbox against the test journal and recipient with
  TesseraDispatchCase, its faults, reconciliation and a journal that forgets); real node loops in
  one image (TesseraNodeLoopTest: bounded waits, stopping the loops, sleepsInRealTime); and node
  processes killed and restarted (crates/manytalk/tests/tessera_nodes.rs). What to assert: the same
  receipt for a retry under the same key, the same state digest on every live replica, nothing
  changed by an answer that is not authoritative. Use when writing, running or debugging tests of a
  TESSERA application, injecting faults, or when a TESSERA test hangs or crawls under manytalk test.
---

# Testing an application on TESSERA

TESSERA's promises are about failure: a request runs at most once per key, every replica applies
the same history, and every answer says what is known (§1.4, §2.2). So a test of a TESSERA
application is mostly a test under faults. The `manytalk` plugin's testing skill
(`manytalk:testing`) holds for everything here: write SUnit tests in the image, run them with
`run_tests`, prove the files with `manytalk test --project .`. How to read each answer is the
`requests` skill (`tessera:requests`); how nodes are started is `tessera:operating`.

## Four levels, from the quickest to the most real

| Level | What it shows | Where it runs |
|---|---|---|
| One home in one image | the application's logic, its rejections, a retry's recorded answer | `run_tests`, `manytalk test` under both executors |
| A simulated group of three | elections, lost replies, crashes at a chosen point, partitions, replay | the same; a run is a function of its seed |
| Node loops in one image | what only real sockets and timers show | `run_tests`, `manytalk test --parallel`; skipped on a virtual clock |
| Node processes | a killed process, its restart over its files, a caller in another process | `cargo test -p manytalk --test tessera_nodes` |

Start at the first level and go down only for what it cannot show.

## One home in one image

A deployment builds a home on a one-replica log in the image: an authority, a configuration,
the home's actor and its root. `TesseraExampleDeployment` is one; an application's own follows
its shape. Through the façade a retry under the same key answers the **recorded result**, and
nothing runs twice:

```smalltalk run
| d alice first again |
d := TesseraExampleDeployment withStock: 1.
alice := d sessionFor: 'alice'.
first := d reserve: 'order-1' for: alice.
again := d reserve: 'order-1' for: alice.
{ first. again. d outboxItems size }
"=> #(0 0 1)"
```

To see the **response** itself, deliver the attempt raw to the home (`submit:`): its `kind`, its
`result`, its `receipt`. A retry under the same key answers the same receipt:

```smalltalk run
| d alice deliver first again |
d := TesseraExampleDeployment withStock: 1.
alice := d sessionFor: 'alice'.
deliver := [ (d home request: #submit: with: (d attemptFor: alice token: 'order-1'
    send: #sellOneFor: withArguments: { 'order-1' })) observation value ].
first := deliver value.
again := deliver value.
{ first kind. first result. again receipt = first receipt. d outboxItems size }
"=> #(#committed 0 true 1)"
```

This level has no faults. Close a deployment when the test ends (`close`), so that its actors
can be collected.

## A simulated group

`TesseraGroupCase` (package `Tessera-Simulation-Tests`) runs a home on a simulated group of three
voters: simulated time, a network whose delays a seed draws, faults the test schedules. Subclass
it, name the root class and the home's classes, and write the test:

```tonel
Class {
	#name : #ShopGroupTest,
	#superclass : #TesseraGroupCase,
	#category : 'Shop-Tests'
}

{ #category : #running }
ShopGroupTest >> rootClass [
	^ #Shop
]

{ #category : #running }
ShopGroupTest >> classNames [
	^ #(#Shop)
]

{ #category : #tests }
ShopGroupTest >> testARetryAfterTheLeaderCrashedSellsOnce [
	| first lost second retry |
	first := self leader.
	self submit: (self attempt: #replenish: with: #(1) token: 'deploy' session: alice attempt: 1) at: first.
	self arm: #afterInstall at: first.
	lost := self submit: (self attempt: #sellOneFor: with: #('order-a') token: 'order-a' session: alice attempt: 1) at: first.
	self assert: lost isNil.
	second := self leader.
	retry := self submit: (self attempt: #sellOneFor: with: #('order-a') token: 'order-a' session: alice attempt: 2) at: second.
	self assert: retry isCommitted.
	self assert: (self outboxAt: second) size equals: 1.
	self fault: { #restart. first } asReadOnlyCopy.
	self runFor: 3000.
	self assert: self digests asSet size equals: 1
]
```

- **Deliver**: `submit:at:` (a request, answered or `nil` when no reply reached the caller),
  `lookUp:at:` (a status lookup), `queryAt:selector:with:` (a strict query);
  `deliver:operation:at:after:` schedules a delivery and answers the queue its response comes
  back on (`responseOn:`), for requests in flight side by side.
- **Run**: `runFor: ticks` advances the world; `leader` is the one voter that leads (the test
  fails if there is none or several); `ask: #roles`, `ask: #leaders`.
- **Leases**: the group runs under fencing mechanism 3's leases (§6.4.3), granted by the case's
  authority from each voter's boot and answered at once, so schedules are unchanged; a lease
  case slows the authority (`authorityTiming`) and takes Raft timing × 100 (`timing`,
  `electionTicks`, `openTicks`), and reads `ask: #leaseStates`, `#leaseTraffic` and
  `#fenceViolations`; every case's `tearDown` asserts the oracle found none, so a case that
  provokes violations takes them (`ask: #takeFenceViolations`). The authority's faults:
  `{ #authority. #stop }`, `{ #authority. #start }`, `{ #authorityRate. aRate }`,
  `{ #withholdGrant. node. aBoolean }`; a voter's: `{ #suspend. node. ticks }`,
  `{ #stallValidation. node. ticks }`, `{ #refuseSigner. node }`, and the broken holders
  `{ #keepLeaseAcrossRestart. node }`, `{ #measureFromLastSending. node }`.
- **Faults**: `fault:` with `{ #crash. node }`, `{ #restart. node }`,
  `{ #partition. groups }`, `{ #heal }`, `{ #corrupt. node. index }`, `{ #rebuild. node }`,
  `{ #withhold. node. aBoolean }` (checkpoint storage taken away or given back),
  `{ #damageCheckpoint. node }`; the
  world's `dropReplyOf:` loses the reply of one delivery; `arm: point at: node` crashes a
  replica at a point of an entry's application: `#beforeApply` (committed, not applied),
  `#afterInstall` (the state installed, the receipt and the outbox not yet), `#beforeReply`.
- **Time**: each voter has a timer for the ledger of elapsed time (§1.5); `timerRate: aRate at:
  node` makes one run fast or slow; `ticks` lists the committed ticks and `ledgers` every
  replica's credited time. A subclass scales the tick interval in `configure:`
  (`withTicksOf:rateBound:`) and reports it.
- **Checkpoints**: `checkpointAt: node` has the leader take a full checkpoint; `inclusions`
  lists every replica's last inclusion record (what qualified), `bases` every voter's log base
  and bytes (`{ node. base. used }`, after compaction); the world's log notes `#restored`,
  `#compacted` and `#installed`.
- **Retirement**: `withRetirementAfter: micros inclusionLag: micros` in `configure:` scales
  `T_retire` (at least 60 s) and the inclusion lag bound; a completion then retires on its own and
  answers `#retiredRequest`; `ask: #inclusionLags` is the lag measured.
- **Sessions**: `close: aSessionClose at: node` delivers a request to close a session — a caller's,
  or the authority's certification relayed (requester `nil`); the authority's `sessionLifetime:`
  scales `T_session` (at least 60 s) and `closeExpiredAt:` reads its clock from the world's time
  (`self now * 1000`) and answers the certifications of the sessions it closed (the authority also
  closes an expired session before any other act of it answers); `closedRunsFrom:limit:` answers the
  runs closed at or above an ID, `certificationFrom:to:` a closed range's certification, and
  `openSessionsBound:` scales Appendix A's 100,000; the leader asks for certification itself
  (`withCertificationEvery:count:` in `configure:` scales it; `certificationReport` at its replica,
  `#certified` in `ask: #authorityLog`); a key of a closed session answers `#closedSession`, and
  after its compaction (`T_retire` after the closure's inclusion) `#sessionRetired` with a
  `disposition`; `withDispositionsFor:bound:` in `configure:` scales the disposition period (at
  least 60 s) and bound.
- **Storage**: `storeQuota` (a subclass's, Appendix A's Q scaled) shrinks each voter's store, so
  that the quotas fill (§2.4): a home's log and what its next copy can take an eighth of Q, the
  group's homes together 70%, reclamation control 10%, readiness 5%, each from its own; a home at
  its quota is still read until its log alone fills it; past its share a write answers
  `#notAdmitted` (`ResourceExhausted`), a lookup or a retry of a recorded key `#outcomeUnknown`, a
  query `#unavailable` (`resourceExhausted`); `storage` reads each store's bytes by class, and the
  world's log notes `#exhausted`.
- **Several homes** (§1.1.2): `newHomeConfiguration` has the case's authority issue a further
  home and its ranges, `openHome:` records it in the world's static directory (`ask:
  #directory`) and opens it in the same group, answering its root or a refusal (`#alreadyOpen`,
  `#otherGroup`, `#refused` past 64 homes, `#noLeader`); address it with the world's
  `invoke:operation:node:home:at:replyTo:`, `homeOf:home:`, `checkpoint:home:at:`. The selectors
  that name no home mean the first. `TesseraSeveralHomesTest` is the example.
- **Several groups** (T50): `groupCount` above one runs that many groups of three voters on the
  same three machines (voters 1 to 3, 4 to 6, …); `newHomeConfigurationInGroup:` (`ask:
  #groupNames`) makes a home of another group, `leaderOfGroup:` reads its leader, and a stager
  fetches from that group's replica on its own machine. Only the first group holds leases and
  writes the history. Build on the abstract `TesseraSeveralGroupsCase` (a class with tests of its
  own would have them run again in every subclass); `TesseraSeveralGroupsTest` is the example.
- **Fetches** (§1.2 rule 5): the world's `fetch:node:home:at:replyTo:` delivers a stager's fetch
  `{ rootOid. limit. leastRevision }` to a replica of the object's home, which answers it at once
  with a `TesseraBundle`, signed by the voter's machine where it carries objects
  (`supplierCredentialOf:home:`); the history notes none of it. `TesseraStagingTest` and
  `TesseraSupplierTest` are the examples.
- **Staging** (§1.2 rules 3 to 8): a request at one home that declares another home's objects
  (`Tessera attemptOn:reading:testing:...`, sent through `invoke:operation:node:home:at:replyTo:`)
  is staged by its leader before the slot and then admitted; it waits for one of four staging
  places, and its turn reads what was staged (a read of a declared mutable object is recorded
  `Rejected(CrossHomeTransaction)`). A stager's configuration scales its staged-byte bound,
  places and deadline (`withStagedBytes:places:deadline:`), and the world's fault
  `#silenceSupplier` makes a supplier silent. `TesseraStagingTest` is the example.
- **Time in staging** (§1.2 rules 6 and 8): the world's faults `#slowSupplier` (an answer with more
  members' bytes than it names arrives later) and `#signEach` (one member to a reply) make a
  supplier slow; `ask: #fetchLog` gives the reply times, and a stager's leader replica answers
  `placeHolds` (when each place was taken, its fetching ended and it was given up, and by whom) and
  `discardedReplies`. `TesseraStagingTimeTest` is the example.
- **Probes and shedding** (§1.2 rule 8): a stager's leader replica answers `probeReport`
  (`{ sent. answered. failed. shed }`) and `shedRecords`; a supplier slow on large answers still
  answers probes at once, so nothing is shed for it, and a silent one is met from any leader by
  silencing it on every voter. `TesseraProbeTest` is the example, its helpers in
  `TesseraStagingCase`.
- **Observations of publication** (§2.3): deliver a `TesseraObservationRequest` as
  `#observePublication:` to the object's home; the answer (`TesseraObservationAnswer`, `codeOf:`)
  reads the state at the observation's revision, and `publicationReport` and
  `publicationRecords` show coalescing, the entries between a receipt and its observation, the
  ticks apart, and the positions held at each receipt. `TesseraPublicationTest` is the example;
  under load, `TesseraObservationLoadTest` (a checkpoint qualified first where the ledger must
  tick: nothing waits on elapsed time before one).
- **Awaiting publication** (§1.2 rule 5): declare an unpublished OID of another home
  (`unusedOidOf:`) and send to it; expect `NotYetPublished`, or `ObjectGone` after a change of
  leader, at the revision `publicationRevisionsOf:` gives (`unpublished:oid:home:position:`,
  `assert:isRecordedAs:`). A turn that does not send to it commits. `TesseraAwaitingTest` is the
  example. A supplier that lags the answer's revision (its voter cut off while the object
  commits) declines the fetch made again, and the next supplier is asked (`fetchLog`;
  `TesseraSeveralGroupsTest`). With the home's entries slower than the deadline
  (`{ #slowAcks. node. ticks }`) or its quorum lost, the attempt gives up its place at its deadline
  and waits at its position (`placeHolds` outcome `#awaitingPublication`); a full queue ends the
  latest such attempt `NotAdmitted(QueueFull)`, and a session closed meanwhile answers it
  `ClosedSession`. An OID of a home the authority issued with no range is looked up at the
  authority (`TesseraLookupTest`); `{ #withholdLookups. aBoolean }` makes the authority
  unreachable and `{ #lookupAnsweredBy. node }` has another machine answer. `{ #renew. node }`
  (or `#authority`) renews a credential and `{ #raiseFloor. identities }` raises every replica's
  floor past those identities (`answerRecords` gives them): refused answers are dropped and asked
  again (`#answerDropped`), and an attempt that staged a member under one ends
  `UnstagedDependency`.
- **Requests and rounds** (§2.3; §7.2 L2292–L2295): `requesterRecords` gives each request's named
  and left attempts (by key digest, as `placeHolds` names a hold's attempt), when it was sent and
  answered, and what was still awaited after the answer. Scale the stager's queue
  (`withQueueOf:groupsOf:`) and `k` (`withObservationOids:`) and report both;
  `{ #holdObservations. home }` holds the requests to a home until `#releaseObservations`. Refill
  freed positions one per reply, never into a full queue. `TesseraObservationRoundsTest` is the
  example.
- **The fetch window** (§1.2 rule 6; §7.2 L2296): up to 16 fetches of a staging on their way at
  once (`fetchWindow`, not scaled), their limits shares of what the bound has left; `fetchLog` gives
  the limits and the arrivals (a probe's limit is zero). `{ #holdFetchesOf. oid }` holds a root's
  fetches until `#releaseFetchesOf`, and `publishBlob:` makes a root too large for a share.
  `TesseraFetchWindowTest` is the example.
- **More than a request holds** (§7.2 L2302): 60 objects of B behind one of a third home, B's
  replica on the stager's machine cut off before B publishes them, `k` scaled to 40
  (`withObservationOids:`; at 478 the case passes the step budget) and the profile's deadline;
  an attempt named in part shows a named count below what it awaits in `requesterRecords`.
  `TesseraMoreThanARequestTest` is the example.
- **Further waits, a chain behind a lagging replica** (§7.2 L2297 to L2299, L2301, L2304):
  `TesseraLaggingReplicaCase` cuts B's replica on the stager's machine off
  (`cutOffTheStagersSupplier`) and publishes at B and a third home C
  (`publishAtB:with:reading:token:`, `publishAtC:with:reading:token:`); the cases with a collected
  member are §7.5's and not run (deletion is disabled). `fetchLog` gives each fetch's least revision
  (its seventh element) and the stager's leader answers `parkedMemory`. Ask a replica between runs
  only while its turn does not wait for its proposal (`waitsForProposal:`), or the question and the
  run wait for each other. `TesseraFurtherWaitTest` and `TesseraChainBehindALaggingReplicaTest` are
  the examples.
- **The cache** (§1.2 rule 8; §7.2 L2211, L2212, L2237, L2258, L2313): off unless a configuration
  gives it room (`withCacheBytes:`; 3 MiB at the gate staging scale). The leader answers
  `cacheReport` (`{ entries. bytes. hits. kept. evicted. dropped }`) and `evictCache`, asked only
  while its turn does not wait for its proposal; `placeHolds` ends with each hold's count toward
  the bound. A case that needs a failed probe lets two deadlines pass after the last answered
  one. `TesseraCacheTest` is the example.
- **Strict queries with declared dependencies** (§2.3, 'Queries that read across homes'; §6.2;
  §7.2 L2314–L2318, L2331–L2343): deliver a QUERY built with `declared` as `#query:`; its
  arguments' stand-ins arrive as qualified references, so reach another home's object through a
  field of the root (`TesseraShopFixture keep:`). Count `readsAt:` and `noOpsAt:` in the
  committed log. For joined deliveries, hold a second dependency at a third home
  (`#holdFetchesOf`) until the stager's `requesterReport` counts an answer, then publish under the
  OID the home gives out next and deliver again. `TesseraDeclaredQueryTest` and
  `TesseraJoinedQueryTest` are the examples; a deposed leader's queries,
  `TesseraDeposedLeaderQueryTest`. A supplier that misstates its lineage or timeline:
  `TesseraMisstatingWorld`'s `{ #misstate. node. home. aspect }` (`TesseraMisstatedSupplierTest`).
- **The outbox against the test journal and recipient** (§6.4.1, §6.4.2, §6.4.5): subclass
  `TesseraDispatchCase` (its home dispatches, `dispatchMode` `#nonProduction`, an outbox quota of
  1,000 bytes; `recipientMode` `#idempotent` or `#nonIdempotent`). Faults: `{ #journal.
  #unavailable }`, `#available`, `#loseReply`, `#ambiguous`, the same for `#recipient`, and
  `{ #recipient. #crashBetweenSeenAndCreate }`; `reconcile: effectId as: #resolve` or `#another`
  takes the operator's part, `forget: effectId` makes the journal lose an item (§6.4.1 L1620).
  Read `journalRecordOf:`, `ordersOf:`, `statesAt:` and `codesOfControls` (1 Registered, 2
  Dispatching, 3 Resolved, 4 UnresolvedDelivery, 5 compacted). A fault fires at the world's next
  run, so `runFor:` after it. `TesseraDispatchTest`, `TesseraUnresolvedDeliveryTest` and
  `TesseraForgettingJournalTest` are the examples.
- **Check**: `digests` (every live replica's state digest), `outboxAt:`, `homeOf:`;
  `historyLines` is the run as the checker's history, in the format's version 11 (each group,
  home, invocation and entry named; the identity authority's further reservations, the outbox's
  control transitions and the calls to the journal and the recipient as events, so a case
  reserves a further range with `reserve:number:for:`), the log from its first entry (the world
  keeps what a compaction drops).

A run is a function of its seed (`seed`) and its script, under both executors, so a failure
repeats. TESSERA's decisive test (§8) is `TesseraGroupTest >> testTheDecisiveTest`.

## Node loops in one image

`TesseraNodeLoopTest` (package `Tessera-Node-Tests`) runs three real node loops in one image:
loopback connections, real time, file stores on disks in memory. `TesseraLeasedNodeLoopTest`
runs the same under leases, the identity authority's loop (`TesseraAuthorityLoop`) in a task of
its own, which takes `#crash` and `#restart` on its inbox. `TesseraSeveralHomesNodeLoopTest`
runs three loops with a replica of each of two homes on each and stages across them (a request
that needs a staging goes through `queued:index:`, not `request: #submit:`, whose direct path
answers in one turn); `TesseraLeasedSeveralHomesNodeLoopTest` adds leases and a lookup. Two rules:

- **Bound every wait**, and stop the loops in `tearDown`: a test left waiting holds a process.
  A home whose loop is gone answers itself, so a stopped loop never leaves a caller hanging.
- **Real time needs a real clock.** `manytalk test`'s reference executor keeps a virtual clock:
  a sleep ends only when nothing else can run and no I/O is pending, so that a run is a function
  of its seed. Loops that poll sockets crawl there. A test that needs real elections skips on a
  virtual clock (`sleepsInRealTime`, asked before any loop runs); it runs in the image
  (`run_tests`) and under `manytalk test --parallel`.

## Node processes

`crates/manytalk/tests/tessera_nodes.rs` starts the identity authority and the nodes as a
deployment does (`tessera:operating`), with 20-second leases, and a caller beside them. Its gate
case is §8's decisive test across processes, in two phases:

1. A request commits at the leader; the harness kills the leader's process (`SIGKILL`); the
   caller's retry under the same key is answered from the record with the same receipt; the
   killed node restarts over its files.
2. The caller sends a sale to the new leader without reading the answer (a lost reply,
   `TesseraNodeCaller >> submitWithoutReply:with:token:as:`), and the harness kills that leader
   at once, wherever the sale stands there. The retry under the same key sells once, a second
   buyer takes the last item, a third is told it is sold out.

Its third case takes the authority away (§7.2) while a caller commits and asks for sessions:
for 5 s (commits go on), for 30 s (they stop once every lease has ended and resume after its
return), and with every node restarted from the facts it keeps (nothing commits until it is
back).

A node process has no crash point to arm from outside, but a restarted node replays its log, so
a kill at any moment is a crash at whatever point the node had reached; to choose the point, use
a simulated group (`arm:at:`). The harness and the caller keep step through the caller's
Transcript lines. The caller, `TesseraNodeCaller`, keeps every delivery it makes, every reply it
gets and every fault it sees, and at the end the group's committed log (`entriesFrom:`), as the
checker's history; the checker written apart from the implementation must accept it. The harness
first takes the operator's steps, so that every process has keys and a credential of its own
(`tessera:operating`); all processes run from the one image that the first step built. A failure
prints every node's standard error, where a node that ended says why.

A case of retirement starts the nodes with scaled intervals (`scaled: #(6400000
60000000 12800000)`: ticks, `T_retire`, the inclusion lag bound, in microseconds; report them),
retries a committed key every 2 s until it is answered `retiredRequest` with its disposition,
and reads that it ran once. Nodes drop the log's prefix a qualifying checkpoint covers, so its
caller keeps the log during the run (`collectEntriesFrom:`, every 100 ms, not only at each
retry) and writes no history with a gap; a
caller that waits minutes runs with `--no-step-limit`. The checker judges the history (format
version 2): a retirement stands only after verified inclusion and `T_retire` by the ledger.

A case of staging across homes (`staging_across_homes`) starts the authority with `homes: 2`
and each node with a replica of each home (`homes:`, `{ rootName. classNames }`
each). Its caller names the home of every delivery (`TesseraNodeCaller atHome:`), declares reads
(`submit:with:reading:token:as:within:`) and writes the history in version 3
(`writeHistory:configurations:entries:`). Use roots whose operation specification the checker
knows (`stock-1`, `shop-1`), or it cannot decide the history; a request that declares an
object and sends to none commits whatever the staging found.

## What to assert

- A retry under the same key answers the **same receipt** (§1.4), wherever it is sent; the
  outbox holds **one** instruction.
- After the faults, every live replica has the **same state digest** (§2.2).
- An answer that is not authoritative (`notAdmitted`, `unavailable`, `redirect`, no reply)
  changed nothing: the caller sends again under the same key.

## Mistakes to avoid

- A retry in a test under a **fresh token or session**: that is a new request and proves nothing
  about at-most-once.
- Asserting on a façade's answer as if it were a response: `Tessera atomicOn:…` answers the
  recorded result (or signals); the response with its receipt comes from a raw delivery.
- A wait on a queue or a reply cell without a bound: a lost reply then hangs the run.
- A real-time test under the reference executor without the `sleepsInRealTime` guard: it crawls
  and times out.

[references/testing.md](references/testing.md) is the page this skill follows.
