<!-- A copy of tessera/docs/testing.md, its links as plain paths: the plugin carries it, since an
     installed plugin does not see the repository. Change both in the same commit (T36). -->

# Testing an application on TESSERA

TESSERA's promises are about failure: a request runs at most once per key, every replica applies
the same history, and every answer says what is known (§1.4, §2.2). So a test of an application
on TESSERA is mostly a test under faults. There are four places to run one, from the quickest to
the most real; each is an SUnit `TestCase` of the project, run in the live image (`run_tests`) and
from the files (`manytalk test --project tessera`), except the last, which is a Rust test of
`manytalk` processes. How to read each answer is `tessera/docs/answers.md`; how to start nodes is
`tessera/docs/deploying.md`.

## One home in one image

`TesseraExampleDeployment` builds a home on a one-replica log in the image: an authority, a
configuration, the home's actor and its root. A test makes sessions and sends requests:

```smalltalk
| d alice first again |
d := TesseraExampleDeployment withStock: 1.
alice := d sessionFor: 'alice'.
first := d reserve: 'order-1' for: alice.
again := d reserve: 'order-1' for: alice.
self assert: again equals: first.
self assert: d outboxItems size equals: 1
```

Through the façade (`Tessera atomicOn:…`) a retry under the same key answers the **recorded
result**, and the outbox holds one instruction. To assert on the **response** itself — its
`kind`, its `result`, its `receipt` — deliver the attempt raw to the home:

```smalltalk
| d alice deliver first again |
d := TesseraExampleDeployment withStock: 1.
alice := d sessionFor: 'alice'.
deliver := [ (d home request: #submit: with: (d attemptFor: alice token: 'order-1'
    send: #sellOneFor: withArguments: { 'order-1' })) observation value ].
first := deliver value.
again := deliver value.
self assert: first isCommitted.
self assert: again receipt equals: first receipt
```

A retry under the same key must answer the same receipt, never a second change. This level has
no faults; use it for an application's logic and its rejections, and `close` the deployment at
the end.

A turn's dependency set (§1.3 L582) is its transition's expected versions, `{ oid. version }`
each in the order of the OIDs; `TesseraHomeTest`'s `dependenciesOfLastTransition` answers them.
Keep a case within the reference executor's step budget, 200 million steps a test with every
actor's steps counted: a turn left running when the budget ends spends the next tests' budgets
too, and under `--parallel` the budget counts every step of the test's worker, which with two
workers runs much of the home's work. Scale the bound, not the objects: the dependency bound's
case opens its home with a bound of 100 (`reopenWithDependencySet:`, the configuration's
`withDependencySet:`), where the profile's 10,000 would have one turn publish 9,999 objects, some
8 s in the image. Two habits keep real-time cases inside it. A wait on real time sleeps between
looks (`SystemClock sleepMillis:`), as `waitUntil:millis:` and the node's port do: a process that
spins on `Processor yield` spends steps on whichever test shares its worker. And bytes are joined
with `TesseraByteWriter join:` or a `TesseraByteWriter`, never by `ByteArray`'s `,` in a loop,
which costs about 118 steps a byte.

A simulated case that spans minutes is mostly Raft's heartbeats under the port's default timing:
some 140 events a simulated second, whatever the home does. Such a case takes Raft timing × 10
(`timing` `#(1500 3000 500 64)`, `electionTicks` 20000), as `TesseraRetirementRecordsTest`,
`TesseraRetiredRangeTest` and `TesseraUnresolvedDrainTest` do. The expanding run's case had come
within a thousandth of the budget; with it, `TesseraRetirementRecordsTest`'s two cases run under the
reference executor in a fifth of the time they took. The runner prints a case's steps only once they
pass 200 million (its "slow at size" lines), so a case near the budget is found by splitting it into
probes run alone under the reference executor (`--filter "Class>>testProbe"`, quoted). A span that
no scaling brings within the budget, such as §7.3's three `T_retire` for the drain test's repeat,
runs as a gate run apart from the suites, a method that is not a test
(`TesseraUnresolvedDrainTest>>gateRunAtTheLeastRetireTime`), and the suites run a shorter span.

## A simulated group

`TesseraGroupCase` (in `Tessera-Simulation-Tests`) runs a home on a simulated group of three
voters (`TesseraWorld`): simulated time, a network whose delays a seed draws, and faults a test
schedules. Subclass it, name the root class (`rootClass`, `classNames`), and in a test:

- deliver requests to a node (`submit:at:`, `lookUp:at:`, `queryAt:selector:with:`), or have one
  delivered later (`deliver:operation:at:after:`), and run the world (`runFor:`);
- inject faults (`fault:`): `{ #crash. node }`, `{ #restart. node }`, `{ #partition. groups }`,
  `{ #heal }`, `{ #corrupt. node. index }`, `{ #rebuild. node }`, `{ #withhold. node. aBoolean }`
  (its checkpoint storage taken away or given back, §7.3), `{ #damageCheckpoint. node }` (its
  copy fails its checksum from then on); drop a delivery's reply (the
  world's `dropReplyOf:`); arm a crash point in a replica (`arm:at:`): `#beforeApply` (an entry
  committed, not applied), `#afterInstall` (its state installed, its receipt and outbox not
  yet), `#beforeReply`;
- run a voter's timer fast or slow (`timerRate:at:`) for the ledger of elapsed time (§1.5), and
  read the committed ticks (`ticks`) and every replica's credited time (`ledgers`); a subclass
  scales the tick interval in `configure:` (`withTicksOf:rateBound:`) and reports it. A voter's
  timer may start at a base of its own, set before the voters boot (`prepareWorld`, the world's
  `timerBase:node:`); a home's wakes run on its voter's timer. `TesseraChurnCase` changes the
  leader with no leader for part of each change (`depose`) and reads each term's waiting tail
  back from the world's log (`tails`: from the tick at which the term's last waiting began, its
  length L on the leader's own timer, the longest time c a tick was outstanding, its sampled
  span), asserting §1.5's bounds (`assertTails:`), that nothing was retired or compacted before
  `T_retire` of the run's clock (`assertRealTimeDelays`), and that every leader elected in the run
  asked for certification once its term began, ready or not (§7.3 L2525;
  `assertEveryLeaderAskedForCertificationSince:`, from the world's `#certificationAsked` lines);
- have the voters send each entry once, as a node's voter does over channels that keep the order
  (`ask: #sendEntriesOnce` in `prepareWorld`; `TesseraGroupOfEntriesSentOnceTest`): a loss is found
  by the next heartbeat's refusal. Without it an entry goes again with each heartbeat until it is
  acknowledged;
- have the leader take a full checkpoint (`checkpointAt:`, §5.1), and read what qualified
  (`inclusions`, every replica's last inclusion record) and how far each voter's log was
  compacted (`bases`: `{ node. base. used }`); the world's `log` notes `#restored`,
  `#compacted` and `#installed` (a follower that took the leader's checkpoint);
- scale `T_retire` and the inclusion lag bound in `configure:` (`withRetirementAfter:inclusionLag:`,
  `T_retire` no less than 60 s) and report them; a completion then retires on its own, and a
  lookup of it answers `#retiredRequest` (§1.5); `ask: #inclusionLags` is the lag measured
  (`{ largest. measured. waiting }`, in simulated milliseconds);
- close a session at a node (`close:at:` with a `TesseraSessionClose`): a caller's request, or the
  identity authority's certification relayed (requester `nil`); scale the authority's `T_session`
  (`sessionLifetime:`, no less than 60 s) and report it, and read its clock from the world's time
  (`closeExpiredAt:`, which moves the authority's clock and answers the runs of the sessions that
  closed by it, `{ low. high }` each: since TM6's slice 6b the authority closes an expired session
  before any act of it answers, so a lease act that moves its clock closes them too); ask the
  authority for the certifications of the runs closed at or above an ID (`closedRunsFrom:limit:`),
  each signed once, or for that of a closed range (`certificationFrom:to:`), and scale its bound on
  open sessions (`openSessionsBound:`, Appendix A's 100,000) and report it; state the deployment's
  session rate (`sessionRate:`, 600 a minute to one caller until then), which a case that asks for
  many sessions of one caller must raise; a key of a closed session that never ran answers
  `#closedSession` (§1.4 rule 4, §1.5); scale the disposition period and bound in `configure:`
  (`withDispositionsFor:bound:`, the period no less than 60 s) and report them: a closed session is
  compacted `T_retire` after its closure's inclusion, and its keys answer `#sessionRetired` with
  their `disposition` (§1.4 rule 1);
- scale the leader's requests for certification in `configure:` (`withCertificationEvery:count:`,
  Appendix A's 6 hours and 1,024) and report them; the leader asks once at its election, ready or
  not (the profile's difference 31), and its record is `certificationReport` (`{ asks. count.
  askedAt. outstanding }`) at its replica; the authority's answers are noted in `ask: #authorityLog`
  as `#certified` (`#certificationRefused` while it is down); `keepCertificationCount: true` at the
  leader's replica is the broken variant of §7.3 L2554, which asks again at every closure;
- shrink each voter's store (`storeQuota`, Appendix A's Q scaled, 64 MiB by default) to reach the
  quotas (§2.4): a home's log and what its next copy can take an eighth of Q, those of every home of
  the group together 70%, reclamation control 10%, readiness 5%, each from its own; a home at its
  quota is still read until its log alone fills it; past its share a write is answered
  `#notAdmitted` (`ResourceExhausted`), a status lookup or a retry of a recorded key
  `#outcomeUnknown`, and a query `#unavailable` (`ResourceExhausted`, as L1002 spells it), and
  `storage` reads each store's bytes by class (`{ node. normal. reclamation. readiness. used. quota
  }`); the world's `log` notes `#exhausted` with the entry's type;
- the group runs under the leases of fencing mechanism 3 (§6.4.3), granted by the case's identity
  authority from each voter's boot, the authority answering at once (`authorityTiming`
  `#(0 0 0 0)`), so a schedule is what it would be without leases; a lease case (as
  `TesseraLeaseTest`) slows the authority (`authorityTiming`: `{ delayMin. delayMax.
  writeTicks. batchTicks }`), takes Raft timing × 100 (`timing`, `electionTicks`, `openTicks`)
  for the profile's 60-minute leases and reports it, and reads `ask: #leaseStates`
  (`{ node. live. remaining. request }`), `#leaseTraffic` (`{ requests. transitions. grants }`)
  and `#fenceViolations`, what the run's oracle found; every case's `tearDown` asserts it found
  nothing, so a case that provokes violations takes them (`ask: #takeFenceViolations`), and the
  world's `authorityTiming:` slows the authority mid-run; the authority's faults are
  `{ #authority. #stop }` and `{ #authority. #start }` (its process ends, and restarts on its
  journal), `{ #authorityRate. aRate }` (its clock) and `{ #withholdGrant. node. aBoolean }`
  (one voter's grants lost); a voter's are `{ #suspend. node. ticks }` (its machine suspended,
  its timer counting on), `{ #stallValidation. node. ticks }`, `{ #refuseSigner. node }` and
  the broken holders `{ #keepLeaseAcrossRestart. node }` and `{ #measureFromLastSending. node }`,
  which the oracle must catch; `TesseraLeaseTest` holds the lease cases;
- restore the group from a backup into a later recovery lineage (§6.4.3; `TesseraRestorationCase`): `backUp`,
  `restore`, then `activate`, which waits until the leases of the old lineage are over (ten minutes here, scaled) and
  declares the baseline, or `declareBaseline` alone. The case's `world` is then the new lineage's group; the old one
  runs on beside it, and `inOld:` asks it. `verdictOn:as:` says what the old voters' stores show about a key.
  `restoreReading:` in place of `restore` waits for the old leases, reads the voters named, and has the new group begin
  with what they show; `reconcile` then hands each home what that settles (`TesseraReconciledGroupTest`). The fault
  `{ #withholdFences. aBoolean }` keeps the authority's statements from the new machines. `TesseraRestoredGroupTest` is
  the example, `TesseraRestorationByChanceTest runSeeds:to:` runs any number of seeds. The history format has no
  lineages yet, so that these cases are judged by their own assertions (`isOutsideTheFormat`);
- open a second home in the same group (§1.1.2): `newHomeConfiguration` has the case's
  authority issue a home and its ranges and makes its configuration from the authority's facts,
  as `setUp` does for the first, and `openHome:` has the world record it in its static
  directory (`ask: #directory`, `{ home. group. generation }` each) and open it, answering its
  root or a refusal (`#alreadyOpen`, `#otherGroup`, `#refused` past 64 homes, `#noLeader`);
  every voter then runs a replica of each home, and both homes' entries share the one log.
  Address a home with the world's
  `invoke:operation:node:home:at:replyTo:`, `homeOf:home:` and `checkpoint:home:at:`; the
  world's selectors that name no home, and the helpers above, mean the home opened first.
  `historyLines` then names every home, each invocation's and each entry's (the format names them
  since its version 3). A voter compacts its log only through a cut every home's copy covers.
  `TesseraSeveralHomesTest` is the example;
- host several groups on the same three machines (T50, a gate configuration beyond
  `P0-default-24`'s one group): a subclass answers `groupCount` with more than one, and the
  world runs that many groups of three voters, voters 1 to 3 the first group's and 4 to 6 the
  second's, each machine running one voter of each; `newHomeConfigurationInGroup:` makes a home
  of the group it names (`ask: #groupNames`), `leaderOfGroup:` reads a group's leader (`leader`
  is the first group's), and a stager fetches from the replica of the fetched home's group on its
  own machine, signed by one machine credential with a role for each group. The second group's
  voters hold no leases (the identity authority's genesis names one group), and the inclusion
  lag is the first group's; the history names every group in which a home is open, each with its
  whole committed log (`committedLogOfGroup:`; the format's version 4, slice 5j), and
  `committedLog` is the first group's. `TesseraSeveralGroupsCase` is
  the ground of two groups, abstract, so that a test class built on it runs only its own cases
  (`manytalk test` takes every `test*` selector of the chain and no `testSelectors` override);
  `TesseraSeveralGroupsTest` is the example;
- fetch from a replica as a stager does (§1.2 rule 5): the world's
  `fetch:node:home:at:replyTo:` delivers `{ rootOid. limit. leastRevision }` to a replica of the
  object's home, leader or follower, which answers at once from its applied state; a
  `TesseraBundle` comes back, signed by the voter's machine where it carries objects
  (`supplierCredentialOf:home:` is the credential its statement verifies for), and the history
  notes none of it. `TesseraStagingTest` is the example; the supplier's answers on one home in one
  image are `TesseraSupplierTest`'s;
- stage a declared dependency (§1.2 rules 3 to 8): send a request at the second home whose
  binding declares the first home's objects (`Tessera attemptOn:reading:testing:requestId:send:
  withArguments:attempt:`) through the world's `invoke:operation:node:home:at:replyTo:`; its
  leader fetches from its own voter's replica of the first home, verifies and stages before the
  slot, and the request is admitted, or refused `NotAdmitted(UnstagedDependency)` or
  `NotAdmitted(LimitExceeded(stagedBytes))`. Deliver several without running the world to fill
  the four staging places (`TesseraStagingTest deliverToSecond:`). Scale the staged-byte bound,
  the places and the deadline in the stager's configuration
  (`withStagedBytes:places:deadline:`, reported by the run), and silence a supplier with the
  world's fault `{ #silenceSupplier. node. home }` (`{ #answerFetches. node. home }` ends it): its
  stager's deadline ends the attempt `NotAdmitted(UnstagedDependency)` and releases the place.
  The admitted turn reads what was staged (`TesseraStagingTest testATurnReadsWhatWasStaged`); a
  read of a declared mutable object is recorded `Rejected(CrossHomeTransaction)`, a read of an
  undeclared one `Rejected(UndeclaredRead)`, and a store into a staged object
  `Rejected(ImmutabilityViolation)`, each naming the object;
- measure time in staging (§1.2 rules 6 and 8): the world's faults `{ #slowSupplier. node. home.
  ticks. bytes }` (an answer carrying more than `bytes` bytes of members arrives `ticks` later, an
  answer with no members, as a probe's, at once; `ticks` 0 ends it) and `{ #signEach. node. home.
  aBoolean }` (the machine signs one member to a reply, so that a chain arrives one member after
  another) make a supplier slow; `ask: #fetchLog` lists the stagers' fetches and their answers, from
  which the reply times follow, and the stager's leader replica answers `placeHolds` — `{ pass.
  queued. taken. ended. released. outcome. members. key. bytes }` for each of the last 256 places
  it gave up, on its timer in microseconds, `key` the digest of the attempt's key, `bytes` its
  count toward the bound — and
  `discardedReplies`. Report what a case measures beside the deadline in force,
  scaled as the gate runs say. `TesseraStagingTimeTest` is the example;
- test probes and early shedding (§1.2 rule 8): a stager's leader replica answers `probeReport` —
  `{ sent. answered. failed. shed }` — and `shedRecords` — `{ at. home. failedAt. oid }` for each
  attempt it shed, on its timer in microseconds —; silence a supplier on every machine
  (`#silenceSupplier` for each voter) to meet it from any leader, and lift it (`#answerFetches`)
  to let it recover. Assert that nothing is shed for a supplier that is slow but answers probes,
  and that no record's `at` is more than a deadline after its `failedAt`. `TesseraProbeTest` is
  the example, on the helpers of `TesseraStagingCase`;
- test observations of publication at the object's home (§2.3): deliver a
  `TesseraObservationRequest` (`requester:timeline:oids:`, a home ID standing in for the stager)
  with the operation `#observePublication:` to a replica
  (`invoke:operation:node:at:replyTo:`);
  its answer is a `TesseraObservationAnswer` (`codeOf:` an OID: `#published`, `#unpublished`,
  `#spent`; `revision`, `credential`), a follower's a redirect. The leader replica answers
  `publicationReport` — `{ received. observations. replaced }` — and
  `publicationRecords` — `{ revision. requests answered. most slot entries since a receipt. most
  ticks since a receipt. fewest positions held at a receipt }`, the ticks apart from the entries,
  as §7.2 L2304 reports them —; the committed log's OBP entries (record 77) give each
  observation's index and revision. To have requests coalesce, deliver them while an evaluation
  holds the slot. `TesseraPublicationTest` is the example; under load, `TesseraObservationLoadTest`
  keeps the home's queue full of its callers' ready attempts, delivered more often than it commits
  (QueueFull refusals are the evidence), and qualifies a checkpoint first where the run needs the
  ledger to tick (a retirement delay runs only from a qualified checkpoint, so a short run
  otherwise has nothing that waits on elapsed time);
- test attempts that await publication (§1.2 rule 5): declare an OID of another home under which
  nothing is published — `unusedOidOf:` gives the last OID of a home's latest block — and send to
  it, test its flag, or leave it alone. The rejection names the observation's revision, which
  `publicationRevisionsOf:` reads from the object's home's committed log;
  `unpublished:oid:home:position:` builds the REJ and `assert:isRecordedAs:` compares it. The
  stager's leader answers `requesterReport` — `{ sent. answered. closed }` — and
  `requesterRecords`; the world's `observationLog` shows each request's way. Change the leader to
  see `ObjectGone`. `TesseraAwaitingTest` is the example. To make a supplier lag the answer's
  revision, partition the voter on the stager's machine from the others while the object commits
  (with several groups, the machine of `leaderOfGroup: 2`, moving the first group's leader off it
  first): its fetch finds nothing published, the fetch made again names the answer's revision and
  is declined, and the next machine's voter is asked. `ask: #fetchLog` shows the suppliers in
  order; a fetch of limit zero is a probe.
  `testAFetchALaggingSupplierDeclinesGoesToAnotherSupplier` of `TesseraSeveralGroupsTest` is the
  example;
- test an attempt that awaits past its deadline (§1.2 rule 5, 'Not a fetch, and not bounded by
  the deadline'; §6.2): make the object's home's entries slower than the deadline while its
  suppliers answer at once with the world's fault `{ #slowAcks. node. ticks }` on its group's
  followers (every acknowledgment the voter sends takes `ticks` more; 0 ends it), or crash two of
  its voters, keeping the one on the stager's machine
  (`loseFirstGroupsQuorumKeepingTheSupplierOf:`). At its deadline the attempt gives up its place
  and waits at its position: its hold's outcome in `placeHolds` is `#awaitingPublication`, or
  `#answerKept` where the answer had arrived and a fetch made after it was still out; the hold of
  its next pass has its own `queued` and `taken`. A queue full of such attempts gives way: open
  the stager's home `withQueueOf:groupsOf:` and deliver at once more than it holds. A session
  closed meanwhile is a `TesseraSessionClose` delivered as `#closeSession:`
  (`deliver:operation:toSecondGroupHome:`). The 5e3 cases of `TesseraSeveralGroupsTest` are the
  examples;
- test what requests for observations name, and their rounds (§2.3, 'What a request names',
  'Rounds are bounded'; §7.2 L2307–L2310): the stager's leader answers `requesterRecords` —
  `{ token. home. OIDs named. named. left. sent. answered. awaiting }` for each of its last 256
  requests and lookups, `named` the attempts it named in the order of their positions, each
  `{ key digest. OIDs awaited. of them named. token of its first pass }`, `left` those that
  awaited and that it did not name, each `{ key digest. OIDs awaited }`, `sent` and `answered` on
  its timer, and `awaiting` the OIDs still awaited from that home once the answer served the
  stagings. A hold in `placeHolds` names its attempt by the same digest (`TesseraRecords
  digestOf:` the decoded key). Scale the stager's queue (`withQueueOf:groupsOf:`) and `k`, the
  OIDs one request names (`withObservationOids:`), and report both. The world's fault
  `{ #holdObservations. home }` holds back every request for observations of the home made from
  then on, as one waits for a leader, until `{ #releaseObservations. home }` sends them in order;
  with `#slowAcks` it lets more attempts await the home than one request names. To let new
  attempts take freed positions, deliver one for each reply that came, never into a full queue,
  which would shed its latest attempt awaiting publication. `TesseraObservationRoundsTest` is the
  example. A home that cannot make an entry, in the group of the home that stages (§7.2 L2142),
  is made so by holding back its observations for the rest of the case while its suppliers
  answer; one whose suppliers do not answer by `#silenceSupplier`. `TesseraFailingHomeTest` runs
  L2297 and L2300 so;
- test the fetch window (§1.2 rule 6, 'Evidence awaiting verification', 'The bound'; §7.2 L2311):
  a staging keeps up to the profile's 16 fetches on their way (`TesseraProfile fetchWindow`, never
  scaled), each fetch for reading naming a share of what the bound has left less the limits of
  those on their way. `ask: #fetchLog` gives each fetch's limit and each reply's arrival, from which
  the most fetches on their way at once and the most bytes their limits came to follow; tell the
  leader's probes from them by their limit of zero. `#signEach` makes every object a fetch of its
  own, and `TesseraShopFixture publishBlob:` a root too large for a share. The world's fault
  `{ #holdFetchesOf. oid }` holds back every stager's fetch of that root until
  `{ #releaseFetchesOf. oid }`, so that one fetch of an attempt is answered at once and another
  later; the world's `observationLog` gives when each request for observations was made, in the
  order of `requesterRecords`. `TesseraFetchWindowTest` is the example. To order a fact's charge
  before a closure is staged (§7.2 L2229), let the closure reach an object of a third home and hold
  that object's fetches: the stager awaits B once its fetches of B are answered (L2311).
  `closureBytesOf:home:` sizes each home's part of such a closure;
- test more than a request holds (§7.2 L2317; §2.3, 'What a request names', 'Rounds are bounded'):
  a third home in the staging home's group (`newHomeConfigurationInGroup:`, `openHome:`) publishes
  an object holding references to 60 of B's (`TesseraShopFixture publishLeaves:`,
  `publishHolderOf:`), and B's voter on the stager's machine is cut off before B publishes them, so
  that every first fetch finds nothing published and the key awaits more OIDs than one request
  names. Scale `k` down (`withObservationOids:` in `scaleSecond:`; 40 in place of 478), not the
  objects up: at the profile's `k` some 1,800 fetches of 600 objects make one pass, past the
  reference executor's step budget. Keep the profile's staging deadline, not the cases' 1 s, so
  that a pass outlasts the holds of B's observations and up to four requests. Fix the order of
  the waits with `#holdFetchesOf` and `#holdObservations`; an attempt named in part has, in
  `requesterRecords`, an entry whose named
  count is less than what it awaits, and its rounds run from the first request that names or
  leaves it to the last that names it. `TesseraMoreThanARequestTest` is the example;
- test further waits and a chain behind a lagging replica (§7.2 L2312, L2314, L2316, L2319; §1.2
  rule 5, 'When an attempt comes to wait', 'After an answer shows an OID published'): stand on
  `TesseraLaggingReplicaCase`. Its `cutOffTheStagersSupplier` cuts B's voter on the stager's
  machine off from the others, the first group's leader moved off it first, so that it lags
  whatever B commits next; `publishAtB:with:reading:token:` and `publishAtC:with:reading:token:`
  publish B's objects and those of a third home C. TESSERA v1.6 describes these cases with a
  replica that lags and moves those with a collected member to §7.5, whose cases are not run:
  deletion is disabled at the gate. `ask: #fetchLog` gives each fetch's least revision as its
  seventh element, 0 for none, and the stager's leader answers `parkedMemory`, `{ key digest.
  homes with a revision. OIDs awaited. answers kept }` for each attempt that gave up its place to
  await publication. Ask a replica between runs only while its turn does not wait for its proposal
  (the world's `waitsForProposal:`, as `parkedMemoryAtA` does): its actor is in that turn, a
  question waits behind it, and the world, which only the test runs, never answers the proposal.
  `TesseraFurtherWaitTest` and `TesseraChainBehindALaggingReplicaTest` are the examples;
- test the cache (§1.2 rule 8, 'An optional cache', 'Early shedding'; §7.2 L2226, L2227, L2252,
  L2273, L2328): a home keeps no cache unless its configuration gives it room
  (`withCacheBytes:`; `TesseraCacheTest cachingStager:` gives the profile's 12 MiB at the gate
  staging scale, 3 MiB). Its leader answers `cacheReport`, `{ entries. bytes. hits. kept. evicted.
  dropped }`, `hits` the items staged from it, and evicts every entry on `evictCache`; ask it only
  while its turn does not wait for its proposal (`waitsForProposal:`, as `evictAt:` does). Count
  what was fetched from `ask: #fetchLog`, the fetches with a limit above zero (`fetchCount`), and
  compare each hold's count toward the bound, the last element of `placeHolds`. A probe answered
  less than a deadline ago is recent and no staging sends another, so a case that needs a failed
  probe lets two deadlines pass after the last answered one. `TesseraCacheTest` is the example,
  `TesseraStagingCacheTest` the cache alone;
- test a lookup at the identity authority (§1.2 rule 5, 'An OID that no home holds'): an OID that no
  home holds is one of a home the authority issued (`authority request: #createHome`) and reserved
  no range to, which the directory does not place (`TesseraLookupTest unheldHome`, `oidOf:serial:`);
  a key at a home that declares it is looked up when its staging begins. The world's fault `{
  #withholdLookups. true }` makes the authority unreachable (lookups are held, and answered once it
  is `false` again), and `{ #lookupAnsweredBy. node }` has that voter's machine answer in its place,
  under a credential the leader refuses (`nil` ends it). `lookupLog` (the world's) notes each lookup
  that reached the authority, `#lookupAnswered` or `#lookupHeld`. To reserve the range afterwards
  and open the home under it, use `homeConfigurationOf:inGroup:` and `openHome:`; the root it
  publishes is serial 1, and the directory then holds the record of that first reservation, by which
  leaders route its OIDs. A further range, which no record a leader holds gives (`authority request:
  #reserveOidsFor:incarnation:` again), is looked up, and its range then cached (slice 5m;
  `TesseraLookupTest>>testAnOidOfARangeNoRecordHoldsIsLookedUpAtOnceAndAwaitsItsHome`); so is an OID
  of a placed home's key outside its reservations. For objects B publishes in such a range,
  `TesseraLookedUpRangeTest` shrinks the ranges to 24 OIDs, as `TesseraFurtherRangeTest` does, and
  has B spend its first reservation (`spendFirstRangeOfB`) on the lagging-replica ground; A's
  leader's `cachedRanges` reads the ranges it cached, asked through `askAWhenFree:` so that no
  question waits behind a turn awaiting its proposal. A send to an OID found in no range is recorded
  `NotYetPublished` naming the turn's own home and the revision its evaluation read
  (`readRevisionOf:`, the response's `revision` less one where no tick was appended meanwhile). A
  rise of the floor (slice 5e4b): `{ #renew. node }` gives that node's machine a credential of the
  next epoch for what it signs from then on (fetches and answers of observations), `{ #renew.
  #authority }` the authority's for its lookup answers, and `{ #raiseFloor. identities }` has the
  issuer sign the next floor, revoking those credential identities, and hands it to every replica
  that is up. Read the identities from the leader's records of answers (`answerRecords`, `{ token.
  home or #authority. identity. epoch. position }` each) or from the world
  (`supplierCredentialOf:home:`). A floor that revokes the authority's first credential refuses its
  statements of issuance too, so record the session at the home first. A dropped answer gives up the
  place at once (`placeHolds` outcome `#answerDropped`), and `lookupReport` (`{ sent. answered.
  closed }`) counts lookups apart from `requesterReport`. The cases of `TesseraLookupTest` are the
  examples;
- test a strict query with declared dependencies (§2.3, 'Queries that read across homes';
  §1.1.4; §7.2 L2329–L2333): build its QUERY with `declared`
  (`TesseraRecords queryReceiver:operation:arguments:declared:` over `Tessera
  declaredReading:testing:`) and deliver its bytes as `#query:` to the leader's replica of the home
  (`invoke:operation:node:home:at:replyTo:`). Its attempt stages at its query key's position as a
  request's does. A world query carries no classes for the stand-ins among its arguments, which
  arrive as qualified references, so let it reach another home's object through a field of the
  home (`TesseraShopFixture keep:`). Count each home's observations of strict reads and its
  `NoOp`s in `ask: #committedLog` (`readsAt:`, `noOpsAt:`). `TesseraDeclaredQueryTest` is the
  example;
- test which joined deliveries of a query key one evaluation serves (§6.2; §7.2 L2346–L2358):
  deliver the same query bytes twice, and to have a delivery join after a fact was staged, hold
  the fetches of a second dependency at a third home (`#holdFetchesOf`, `#releaseFetchesOf`; a
  staging awaits a home's observation only once it knows of nothing more to fetch from that
  home), run until the stager's `requesterReport` counts an answer, then publish under the OID
  the home gives out next and deliver again. `#holdObservations` keeps a request sent but
  unanswered. `responseOn:` takes the response off its queue, so keep it in a temporary.
  `TesseraJoinedQueryTest` is the example (`heldSupplier` and `waitingStager` are
  `TesseraStagingCase`'s);
- test a supplier that misstates (§7.2 L2340) on `TesseraMisstatingWorld`, a world of the tests
  that a case's `setUp` spawns in place of `TesseraWorld`: `{ #misstate. node. home. aspect }`
  has that replica's answers with objects state another `#lineage` or `#timeline`, signed as its
  machine signs them, and `aspect` nil ends it. `TesseraMisstatedSupplierTest` is the example;
- test the outbox against the test journal and the test recipient (§6.4.1, §6.4.2, §6.4.5; TM6's
  slices 6h to 6m): `TesseraDispatchCase` has its home dispatch (`dispatchMode` `#nonProduction`, an
  outbox quota of 1,000 bytes) and the world use them (`useDispatch:seed:`, its recipient
  `#idempotent` unless `recipientMode` says `#nonIdempotent`). Their faults are `{ #journal.
  #unavailable }`, `#available`, `#loseReply` (the next call takes effect and its answer is lost)
  and `#ambiguous`, the same for `#recipient`, and `{ #recipient. #crashBetweenSeenAndCreate }`
  (L2673's defect); the test takes the operator's part with `reconcile: effectId as: #resolve` or
  `#another` (§6.4.5 L1796), the world's operator authorizing a further attempt, or resolving an
  item as not ordered, only on its finding that no attempt made an order and none can still arrive,
  none held unsent and none in flight (§6.4.2 L1649, L1651; a resolution on an order it finds needs
  none), and noting what stood against it otherwise (`notAuthorizedOf:` and `notResolvedOf:`:
  `#orderMade`, `#callInFlight`, `#authorizationUnsent`), and makes the journal fail its assumption
  with `forget: effectId` (§6.4.1 L1631). Read the journal's record of an effect
  (`journalRecordOf:`, `{ state. attempts. resolution }`), the orders the recipient made
  (`ordersOf:`), each replica's items (`statesAt:`, `{ effectId. state. attempt }`) and the
  committed `OutboxControl` changes (`outboxControls`, `codesOfControls`: 1 Registered, 2
  Dispatching, 3 Resolved, 4 UnresolvedDelivery, 5 compacted). Every fault is scheduled at the
  present time and fires at the world's next run. `TesseraDispatchTest`,
  `TesseraUnresolvedDeliveryTest` and `TesseraForgettingJournalTest` are the examples;
- check the replicas: `digests` is every live replica's state digest, equal once they applied the
  same prefix (§2.2); `historyLines` is the run as the checker's history, in the format's
  version 12 (each group and home named, the identity authority's further reservations, the
  outbox's control transitions and the calls to the journal and the recipient among its
  events), with the log from its first entry (the world keeps what a compaction drops), so a run
  that retires, closes and compacts goes to the checker too. A case that has the authority reserve
  a further range itself does it with `reserve:number:for:`, so that the history carries it.

A run is a function of its seed and its script, under both executors, so a failure repeats.
TESSERA's decisive test (§8) is `TesseraGroupTest >> testTheDecisiveTest`. The history goes to
the checker written apart from the implementation (`tessera/docs/checker.md`,
`tessera/docs/history-format.md`).

### Random schedules

`TesseraGroupScheduleTest` runs a group through a schedule that a seed draws: requests, repeated and
looked up at any node, while voters crash, are cut off, sleep or are rebuilt. In the end every answer that
a caller got has to agree with how its request ended, and the stock with the sum of them. A test runs one
seed. Run many after a change to the voter, the log, admission or recovery, as several processes:

```sh
manytalk run --image tessera.mtimage --no-step-limit \
    --eval "TesseraGroupScheduleTest runSeeds: 1 to: 100 mode: #rebuild"
```

The modes are `#plain`, `#rebuild` and `#retire`, a seed takes about three seconds, and a seed that breaks
something is named with what it broke. `TesseraRaftNodeTest runSchedule:steps:` does the same for the
voters alone, some twenty times as fast.

## Nodes in one image

`TesseraNodeLoopTest` (in `Tessera-Node-Tests`) runs three real node loops in one process of
the image: real loopback connections, real time, file stores on disks in memory. Use it to
check what only real sockets and timers show. `TesseraLeasedNodeLoopTest` runs its tests again
under fencing mechanism 3 (§6.4.3), the identity authority's loop (`TesseraAuthorityLoop`) in a
task of its own granting the voters' leases; its inbox takes `#crash` and `#restart`, so a test
can take the authority away and bring it back. `TesseraAuthorityLoopTest` reaches that loop over
real connections. `TesseraSeveralHomesNodeLoopTest` runs three loops with a replica of each of two
homes on each (`TesseraNodeLoop address:peers:group:store:homes:timing:`, each replica's address
naming its home with `TesseraNodeAddress forHome:`), and stages across them: its `queued:index:`
hands a request to the home's queue as a node's server does, and waits on the reply cell for an
answer that comes after a staging. `TesseraLeasedSeveralHomesNodeLoopTest` runs its tests again
under leases, adding a lookup at the authority's process. Three rules:

- **Bound every wait**, and stop the loops in `tearDown`. A home whose loop is gone answers
  itself, but a test left waiting holds a process.
- **Real time needs a real clock.** `manytalk test`'s reference executor keeps a virtual clock:
  a sleep ends only when nothing else can run and no I/O is pending, so that a run is a function
  of its seed. Loops that poll sockets crawl there. A test that needs real elections and
  heartbeats skips on a virtual clock (`sleepsInRealTime`, asked before any loop runs) and runs
  in the image and under `--parallel`.
- **Leave room in the time limit.** The leased cases wait out an election (2 to 4 s), a lease
  (4 s) or T_retire (3.2 s at a unit test's scale), so one takes 8 to 9 s, close to the parallel
  runner's limit of 10 s a test. Run them with `--timeout 30`, and keep their schedules: the
  election timeout's comment (`TesseraNodeLoop defaultTiming`) says why shorter elections fail
  under leases.

## Processes

`crates/manytalk/tests/tessera_nodes.rs` starts the identity authority and the nodes as a deployment
does (`tessera/docs/deploying.md`), with 20-second leases (decision T39), and a caller beside them,
and kills and restarts processes. Every connection between them is a channel (§6.5.4): before the
first case the harness carries out the operator's steps, each a process on its machine's own
directories, and every case runs over copies of what they left. Its smallest case is a deployment of
one voter, whose caller commits once, retries and reads. Its gate case is §8's decisive test across
processes, in two phases:

1. A request commits at the leader. The harness kills the leader's process (`SIGKILL`); the
   caller's retry under the same key is answered from the record with the same receipt, and the
   killed node comes back over its files.
2. The caller sends a sale to the new leader without reading the answer: a lost reply. The
   harness kills that leader at once, wherever the sale stands there: not yet committed,
   committed but not applied, applied, or answered. The retry under the same key sells once, a
   second buyer takes the last item, and a third is told it is sold out.

Its caller (`TesseraNodeCaller`) keeps what it sends and receives, the faults it sees, and the
group's committed log a node gives it, as a history in the checker's format
(`tessera/docs/history-format.md`); the checker written apart must accept it
(`tessera/docs/checker.md`).

Its third case takes the authority away (§7.2): a caller commits a new request every 100 ms and
asks for a session every 2 s while the harness kills the authority for 5 s (no commit stops for
more than 3 s, a session is refused only while it is away), for 30 s (commits stop once every
lease has ended and resume within 30 s of its return), and with every node, the nodes started
again from the facts they keep (nothing commits until it is back). The processes load the image
that the operator's first step built (`run --image`), so that a restart is quick and the outage
stays shorter than the margin.

Its fourth case retires a key (§1.5, §1.4 rule 2): the nodes start with scaled intervals
(`scaled:`, `tessera/docs/deploying.md`: ticks every 6.4 s, `T_retire` 60 s, an inclusion lag
bound of 12.8 s); the caller commits a request and retries it every 2 s until it is answered
`retiredRequest` with the completion's disposition, retries it under another binding, which a
retired key answers the same way, and reads that the request ran once. Because a node drops the
log's prefix that a qualifying checkpoint covers, the caller keeps the committed log as the run
goes (`collectEntriesFrom:`, every 100 ms between the retries), merged by index, and refuses to
write a history with a gap: fetched only every 2 s, a loaded machine once let the nodes compact
entries before the caller had them. It
runs without the step budget (`--no-step-limit`), as a caller waiting minutes must. The checker
judges its history in the format's version 2: the retirement after the completion's verified
inclusion and `T_retire` credited by the ledger (§1.5). With `TESSERA_KEEP_HISTORIES` set to a
directory, the case keeps the history there, and the caller's line beside it. Since TM6's slice
6k the same run closes a session across processes: bob's session holds one completion, and the
caller closes it at the authority's process (its wire's record 3). The leader, which asks the
authority for certification every 15 s (the run's fourth scaled interval, Appendix A's 6 hours
to 24 hours of `T_retire`), closes the certified range, and compacts it to a retired range once
`T_retire` has been credited since its inclusion and bob's completion is retired. The caller
waits for both and writes the history in version 10, with the `closeRange` and `compactRange`
entries, which the checker judges.

Its fifth case stages across the homes of a group (TM5's slice 5i3): the authority's process
makes a deployment of two homes, each node runs a replica of each (`homes:`), and the caller
names the home of each delivery (`TesseraNodeCaller atHome:`). It publishes an item at the first
home, then sends the second home requests that declare for reading the item, an OID of the
first home under which nothing is published, and an OID of a home never issued: the leader
stages each (a fetch, an observation, a lookup at the authority's process) and each commits,
since none sends to what it declares. A further request's reply is lost and the harness kills
the leader; the retry commits once. The caller writes the history in the format's version 5
(`writeHistory:configurations:entries:`). Both homes are the simulated cases' shop
(`TesseraShopFixture`, `shop-1`), whose results the checker computes again.

Its sixth case is §7.3's drain test across processes (L2502–L2510; TM6's slice 6k2): the nodes
dispatch the stock's outbox (`journal:port:outboxQuota:`, `tessera/docs/deploying.md`) to the
non-production journal's process (`TesseraJournalMain`, an idempotent test recipient) under an
outbox quota of 420 bytes, two sales' items. The caller replenishes, sells once and waits until
the sale's item is compacted; the harness then kills the journal's process. The caller sells
until a sale is refused `NotAdmitted(OutboxBacklogExceeded)`, against no key, and shows that a
mutation without effects, a retry of an admitted sale (answered from its record) and a strict
read go on; the harness starts the journal again over its data directory, which replays its
records. The caller waits until the items drain, sends the refused key again, which commits,
and reads the count, which shows every sale ran once. It writes the history in the format's
version 10 with the journal's calls as the journal's process noted them, each at the time it
handled it on the caller's time line (both read the clock that counts through sleep, H13), and
the checker judges the items' lifecycle against them.

Three cases are the trust layer's. In one a deployment of one voter has machines that **enroll** by
themselves, while a party with a copy of a machine's secret asks after it and gets nothing (§6.5.3;
TM7's slice 7f). In the other the **credential floor rises under load** (slice 7g): an operator, each
of its acts a process, revokes three machines, of which the third forces the floor up since a floor
lists two revocations there, then a voter, provisions that voter again and starts it, and the
harness kills another node, so that every further commit needs the vote of the one that came back. The
caller commits throughout; a session issued at the start and used at the end is stated anew. The case
fails if a machine in reach had to enroll again.
In the third the **machines' keys change under load** (slice 7h): the operator orders that each node
change its key pair, one after the other and the leader among them, and then the authority's own
machine (`tessera/docs/deploying.md`, "Changing a machine's key"). The keys directory of each holds
one pair in place of the other afterwards, nobody enrolls again, and a node that is killed then
starts with its new key.

Run them with `cargo test -p manytalk --test tessera_nodes`. Their processes build their own
images, so a run takes about three minutes, and the retirement case five.

### A relay in the path

`crates/manytalk/tests/tessera_relay.rs` puts a relay between every two processes of a group: the
adversary of §6.5.1, who controls the network and holds no key. It passes on what they say, and
meanwhile records, changes, repeats, exchanges, cuts, stalls or slows it (`tessera_harness/relay.rs`;
the two files share the harness `tessera_harness`). The caller commits all the while, each request
tried again under its key until it is answered, and reads after every fifth commit. At a case's end the
count read is the number of commits, every node's log is the others', and the checker accepts the
history. The cases (TM7's slice 7l):

| Case | What the relay does | What holds |
|---|---|---|
| M2-01 | records a whole run | no key, secret, credential, machine's name, identifier or content is in it |
| M2-02 | completes a handshake with each side and passes on both openings | each side refuses the other |
| M2-03 | changes a bit in a handshake, an opening, an entry, an answer | the connection ends, the group goes on over another |
| M2-04 | repeats a connection and a record, exchanges two records | no effect |
| M2-05 | stalls the leader's connections and tells nobody | another leads; every strict read counts right |
| M2-05 | stalls the connections that a node or the caller has, and passes new ones on: a path that forgot them (slice 7n) | after ten seconds of silence others are opened, and the caller has its answer |
| M2-05 | does the same to a node's channels to the authority, on one of which it only listens | both are opened anew, the quiet one too, within 50 seconds |
| M2-06 | loses what the leader sends, or what it is sent | another leads, and it learns so |
| M2-07 | cuts at each stage of a connection | a connection that failed; the retry answers once |
| M2-08 | passes the largest openings on in pieces of 1, 536 and 1,460 bytes, and slower than the deadline | they open; the slow one ends at the deadline |
| M2-09 | sends an opening a byte a second | closed at the opening deadline, 10 s |
| M2-10 | holds every pending place while a peer returns | the peer is back after the deadline |
| M2-11 | delays everything by 20 and by 100 ms each way | the group commits, more slowly, and no election starts without a cause |
| M2-12 | lets a voter return that needs a checkpoint | it catches up, and the leader stays |
| M2-12 | the same at 8,000 bytes a second, on which a checkpoint takes longer than an election | the same; the checkpoint goes once, or twice where the first was on a channel that ended |

Run them with `cargo test -p manytalk --test tessera_relay`. The cases M1-04 to M1-08, here, in
`run.rs` and in `tessera_nodes.rs`, run also on an address of this machine on a network, where
`TESSERA_NETWORK_ADDRESS` names it. They open listeners that the network can reach, so set it only
where that is agreed; without it they say that they were skipped. `TESSERA_DELAYS=1,20,100,300` names
other delays for M2-11, in milliseconds, and `TESSERA_RATE` another rate for M2-12, in bytes a second.

### On several machines

`tessera/tools/machines_run.py` founds deployments on several machines, one voter on each of the first
three, and plays the cases that need more than one machine (TM7's slice 7l). It is no part of
`scripts/check.sh`. Python's standard library is all it needs.

```sh
python3 -B tessera/tools/machines_run.py inventory.json --report report.json
```

**The inventory** says which machines there are. It names hosts and addresses, so never commit one;
`tessera/tools/machines_example.json` shows its form. `authority` and `caller` are the numbers of the
machines that have those processes too, and each machine has:

| Field | What |
|---|---|
| `number` | 1, 2, 3, …; the report knows the machine by it and by its system alone |
| `reach` | `"here"`, a directory of this machine, or `{"ssh": "<alias>"}`; how `ssh` reaches the alias, with which account and key, is your own set-up of it |
| `system` | `macOS`, `Linux` or `Windows` |
| `directory` | a directory for the run, which must not exist: the program makes it, and removes it at the end |
| `address`, `ports` | where its processes listen: `peer`, `client`, `authority`, `gate`, and `signal`, which is always on loopback. `here`, both may be left out: 127.0.0.1, and ports that are free |
| `manytalk`, `image` | the binary and the project's image; without them both are built there, from this repository's last commit, which goes there as a git bundle |
| `tools`, `python`, `programs` | the directory of `second_peer`; Python with OpenSSL 3.5; directories to put before `PATH` for the build |

- **Nothing beyond loopback** is opened, and `ssh` is not called, without `--network`. With it the
  program first names every address and port.
- **Three machines `here`** are three directories of this one. That tests the program and the cases'
  logic on loopback, and says nothing about a network.
- **The operator's steps** (`tessera/docs/deploying.md`, "Letting machines enroll") are played as an
  operator would, each on its machine. The program carries the public files and each machine's own
  enrollment secret, which passes through its memory; it writes, prints and logs none.
- **Each process ends by itself** after fifteen minutes at most, three hours where somebody has to help,
  on its own machine, whatever becomes of the program. The program ends them by the id that their
  supervisor wrote, never by a name. After the runs, a failure or an interrupt it removes its
  directories, and it says what is left. Only where the program itself is killed do the directories
  stay, and the next run refuses them until you remove them.
- **A network filter on a machine**, one that judges each program's connections, may hold up a program
  that it does not know. On a Mac with such filters the first opening beyond loopback of a new `manytalk`
  file took 5 to 11 seconds and each later one 0.2; on one without, the first was as quick as the others.
  Past ten seconds the opening is refused. A node asks again by itself; so does this program where a machine
  enrolls, and the report counts it (`enrollments_asked_again`).
- **`--only M3-03`** plays one run, `--list` names them all, `--report` writes the results as JSON,
  `--histories` keeps the histories. They go to the checker, which `cargo` builds here.

| Run | What it plays |
|---|---|
| M3-01 | a channel from each machine to each other |
| M3-02 | statements of every type signed on one machine and judged on the others, whole and with a byte changed |
| M3-03 | §8's decisive case, the leader's process killed twice |
| M3-07 | a machine that nobody has seen enrolls at its first start and is counted |
| M3-08 | the leader revoked while it commits; it stays out, also after a restart, until it is provisioned again |
| M3-09 | the leader changes its key pair while the group commits |
| M3-10 | a data directory copied to another machine, without its keys: no channel, no enrollment, no start |
| M3-11 | the second peer on another machine than the node: it enrolls, opens and accepts, honestly and with its hostile variants; five need an earlier connection, a revoked machine or the issuer's key, and `two_peer_run.py` alone plays them |
| M3-12 | the images compared, and a checkpoint of one node verified on others |

M3-04, 05, 06 and 13 need somebody at a machine: to take it off the network, to put it to sleep, to set
its clock, or to leave all of them alone for an hour. `--attended` plays these instead of the others.
Each says what to do and waits for Enter.

### The machine-trust gate across processes

`crates/manytalk/tests/tessera_gate.rs` holds the cases of the machine-trust gate (§7.10) that need
real processes and are no attack on the path (TM7's slice 7z). A relay stands between every two
processes, to count and to cut; the caller, the logs and the checker judge as in the cases with a
relay.

| Case | What happens | What holds |
|---|---|---|
| Keys are not state | a private key or secret, whole and by halves, is planted in a data directory, an error file and a line, as bytes, hex, base64 and the way a ByteArray prints | the search finds every one, and a case that left one fails |
| A machine from a backup | a copy of a voter's data without its keys and secrets starts beside the voter, then in its place | the process ends and says why; it opens no channel and enrolls nowhere |
| Pending connections | 160 connections that say nothing, half at a voter's port for its peers and half at that for callers | commits go on, open channels stay, each connection ends at the opening deadline, and an opening tried again succeeds |
| The pools are separate | callers fill a voter's pool, scaled to four channels, and the voter starts again | it opens its channels to the other voters and the authority, and its vote counts |
| A peer that does not read | a caller asks the leader two thousand times for the group's whole log and takes no answer | commits go on without a pause, no other channel ends, and its own ends once it has taken nothing for ten seconds |
| Rotation without an operator | three rotation periods, the authority away for a part of each, one voter out of its reach until the floor has passed its credential | commits go on, the epochs advance, the voter is refused and then enrolls by itself |

Run them with `cargo test -p manytalk --test tessera_gate`. The last case takes periods of 12 seconds,
which show the mechanism and are no gate run, since Appendix A lets one scale the period to no less
than 60 seconds; `TESSERA_LONG=1` runs it with those, in about five minutes.

**Keys are not state.** Every case here, in `tessera_nodes.rs` and in `tessera_relay.rs` ends with a search (`case_ends`,
`tessera_harness/keys.rs`): no private key and no secret of any machine, those destroyed in the
meantime included, stands in a data directory, the image, a line or an error file. It knows each key
from its file, at which it looks every 50 ms while the case runs, so that one which lived for less
is missed. The keys of a channel are in no file; the search cannot know them.

With `TESSERA_KEEP_LINES` set to a directory, a case that ends well keeps what each process wrote
there, each line behind the seconds since the tests began.

**On Linux** a login often allows 1,024 open files. On a machine with many processors `cargo test` runs
all the cases of a program at once, and `tessera_relay` then needs more: processes and relays end with
"Too many open files". `ulimit -Sn "$(ulimit -Hn)"` before the run raises it for that shell alone.

**On a busy Linux machine** a test that times connections can lose seconds once, at the moment in which its own
process goes past 64, 128, 256 or 512 open files: the kernel then lets every thread that opens something wait.
The test binaries make room for that many files before they start their first program, and the program does before its
first thread.

## Bytes from outside

What reads bytes that another machine sent answers or refuses, and nothing else: an error that nobody
expects ends the process. `TesseraFalsifier` makes the messages for a test of such a reader. It takes a
valid message and replaces each element at each depth, those inside a signed object among them, by a
value of every other kind; it empties, shortens and lengthens every array, and changes and cuts the
bytes. `refutationsOf:refusing:do:` answers what a reader took ill, in words:

```smalltalk
self
	assert: (TesseraFalsifier
		refutationsOf: { { 'submit'. TesseraWire submit: attempt } }
		refusing: { TesseraFrameError }
		do: [ :bytes | TesseraWire deliveryFrom: bytes ])
	equals: ''
```

What comes before a machine has proved who it is has a bound of elements beside its bound of bytes
(`TesseraProfile openingElements`, `recordElements`; `TesseraTce decode:elements:`), so that no such
message costs the reader much: `TesseraBudgetTest` holds the costliest against it. A reader of such bytes
that is added decodes with `TesseraTrustRecords structureOf:elements:`.

A wire, a signed record or a message that is added gets such a test. `TesseraLoopRequestsTest` sends the
worst of them through a connection to a loop that has to go on.

## What to assert

- A retry under the same key answers the **same receipt** (§1.4), wherever it is sent.
- After the faults, every live replica has the **same state digest** (§2.2).
- An answer that is not authoritative (`notAdmitted`, `unavailable`, `redirect`) changed nothing:
  the caller may send again under the same key (`tessera/docs/answers.md`).
