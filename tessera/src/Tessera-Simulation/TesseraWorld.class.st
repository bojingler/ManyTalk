"I am the behaviour of the actor that is a simulated deployment's world (the TESSERA session's TM2 world design): simulated time and its events (TesseraEventQueue), the network between the voters — every message an event delivered after a delay the seeded generator draws, lost when its link is cut or its destination is down —, the voters' Raft (TesseraRaftNode, plain objects over their TesseraMemoryStore, which a crash keeps), their timers, the faults a script schedules (crash, restart, partition, heal, corrupt, rebuild, a reply dropped, a crash point armed, checkpoint storage withheld or a copy damaged, a supplier silenced, slowed or made to sign one member to a reply, a voter's acknowledgments slowed, a home's observations held back, the fetches of an object held back, a machine's credential renewed, the floor raised), and the homes of its groups: for each home open (openHome:replyTo:) one TesseraHome actor per voter of its group, its replica, which reaches its voter through a TesseraWorldLogPort. Nothing runs until runUntil:replyTo: says how far: I then take the events due by then in order and answer on the caller's queue when none is left before that time. An event for a replica — deliveries (invoke:operation:node:home:at:replyTo:), a notice to apply through an index, the answer to its proposal, its voter's election (#led), a wake it asked for, a test's probe or checkpoint — hands it the baton: I take no further event until it yields (by waiting for its proposal, or at the end of its turn) or crashes, so that one replica works at a time and a run is a pure function of its script and seed under both executors. An event for a replica whose turn waits for its proposal is put off until that turn is over — kept apart in the order it came (putOff:for:, deferred) and scheduled a tick after the proposal is answered or the voter crashes (releasePutOff:), not tried again every tick, which made a slow commit cost a run an event for every tick it waited (TM5's slice 5e5a) —, except a wake of the ledger's schedule, which goes to the waiting turn on its proposal's reply cell with the baton, since a tick may be proposed while an entry of the home is unresolved; the baton comes back by yieldWaitingFrom:incarnation:, the proposal still waiting (wakeWaiting:token:; §1.2, §1.5; TM5's slice 5e5a). A delivery reaches a free replica at once; one that arrives while the replica's turn waits for its proposal waits in the replica's inbox and is received with the others after that turn, so that §6.2's waiting groups form (TesseraHome worldServe:); a replica is served again while groups wait in its queue. A proposal is answered { index. term } once its entry commits, or #lost when its voter leaves leadership first; a replica whose incarnation is gone is answered #crashed, so that no turn waits for an answer that never comes (a reply cell is polled). While a replica's turn waits for its proposal its actor is in that turn, so that a question a test sends it between runs waits until a run of mine answers the proposal: waitsForProposal: says whether it waits (TM5's slice 5e6). Each voter has a timer for the ledger of elapsed time (§1.5; clocks: { origin. base. rate }, and from TM6's slice 6d2b the boot base after them): its reading in whole microseconds, one simulated tick a millisecond, started again at each boot from its boot base, its rate an exact number a script sets (timerRate:node:at:). A home's tick (proposeTick:replica:incarnation:) and inclusion record (proposeInclusion:replica:incarnation:) are appended by its voter as leader, which takes its commit index and then its timer's reading; nobody waits for their commit, and the replica is answered the position each was appended at, or nil (…replyTo:), so that the entry it proposes next names the revision it will be applied at (TesseraHome nextRevision; TM5's slice 5e5a). A replica asks to be woken once its voter's timer has run a delay (wake:incarnation:afterReading:token:; wake:incarnation:after:token: counts simulated ticks). Full checkpoints (TM4's slice 4b): a voter's store keeps a copy of each home (storeCheckpoint:home:cut:replica:incarnation:replyTo:), the voter says who holds which (holdersOf:incarnation:replyTo:), a fresh replica loads its home's copy (storedCheckpointOf:replica:incarnation:replyTo:, noted #restored); after an inclusion record the store drops its log's prefix through the cut as far as every home's copy covers it (compactThrough:replica:incarnation:, noted #compacted; TM4's slice 4b2), a replica whose entries were dropped is answered #compacted and goes on from its copy, and a voter that takes a leader's checkpoints in place of entries is noted #installed; bases lists every store's base and bytes. The inclusion lag (§1.5; TM4's slice 4c) is measured as entries first commit (seen): each completion waits (unincluded) from its commit until an inclusion record of its home whose cut covers it commits, and the time it waited is kept (lags; inclusionLags answers the largest, how many were measured and how many still wait) — a bound from above, since verified inclusion is the record's tick, read before it commits. history answers what the callers sent and received, and what was dropped; log, the voters' notices and the faults; committedLogOfGroup:, a group's whole committed log (committedLog the first group's): the entries its voters' compactions dropped, kept by group as the first store to drop them held them (archive; TM4's slice 4g; by group from TM5's follow-up slice 5j), then the committed entries after the base of the voter that committed most, so that a history holds every entry from the first.

Several homes in one group (TM5's slice 5a2): a replica is named by its key { node. home } (replicaOf:home:). Its replica actor, its waiting proposal and its inbox are kept by that key (homes, pending, inboxes), the baton (busy) is held by one replica, and the events for a replica name it ({ #deliver. replica. delivery }, #serve, #apply, #arm, #answer, #led, #wake, #rangeGrant, #fetched, #observed, #probe, #checkpoint, #floor), while a voter's events (#net, #timer, #validate, #releaseEligibility and the leases') name the voter; a suspension puts off both kinds for the voter (nodeOfEvent:). A world log port names its replica in every call. A voter's commit tells each replica on it to apply, its election tells each (#led), its loss of leadership answers each one's waiting proposal #lost, and its crash ends all of them. openHome:replyTo: opens a further home in its group, refusing one open already (#alreadyOpen), gives every voter of the group that is up its replica, and tells each of the group's stores the group's homes (TesseraMemoryStore homes:), so that a compaction keeps what each home still needs (L1015); the homes are kept by id (configurations) and in the order they opened (homeOrder, homesOpen). Before its replicas exist, a home is recorded in the deployment's static directory (directory, a TesseraDirectory; TM5's slice 5a3, §1.1.2's second step: the identity authority issued its ID, the directory records its group, then the group commits its creation): in the group its configuration names, at placement generation 1, a configuration of a group I do not host answered #otherGroup and a home past the profile's 64 #refused; directory reads it ({ home. group. generation } each). The selectors that name no home — invoke:operation:node:at:replyTo:, homeOf:, arm:node:at:, probe:node:at:, checkpoint:at:, the fault #diverge — mean the home opened first (firstHome), and the history is that home's (its configuration; the history's next version, TM5's slice 5a4, names every home).

Under fencing mechanism 3 (TM4's slice 4f3): told before it starts to use an identity authority actor (useAuthority:seed:timing:), a world holds its voters' leases through a TesseraWorldLeases (leases), which gives each voter incarnation a lease holder as its fence at boot, keeps the holders' timers up to date before each call of a voter (deliveries, timers, proposals, ticks, inclusion records) and services them after it, and carries the authority's traffic as events of their own (#leaseRequest, #leasePropose, #leaseGrants, #leaseGrant, #leaseDue; a replica's requests for further ranges, #rangeRequest and #rangeGrant, TM4's slice 4f5), timed by the authority's clock (the #authority timer, from time 0 at rate 1) and by delays from a generator of its own, so that a run without an authority draws and schedules exactly what it did before. Inspectors: leases, leaseTraffic, fenceViolations (the oracle's), validationCount, authorityLog; eventsHandled counts every event taken, for the cost of simulated time (4f's Q4). spawnSeed:voters:timing:delays: spawns a world with Raft timing and delays of a test's choosing (the lease cases' Raft × 100).

A voter's machine may be suspended ({ #suspend. node. ticks }; §7.6 L2723, L1706): every event for the voter or its replicas — a message to it, its timers, its replicas' deliveries, notices and wakes, its holder's grants and wakes — that falls due before the resume is put off to the resume, in order (suspended), while its timer counts on, as a timer that counts through sleep does; on resuming, its holder reads the time that passed. The node faults of the lease cases (TM4's slice 4f3): { #stallValidation. node. ticks } defers the voter's validation for a while (TesseraRaftNode deferValidation:, then revalidate at { #validate. node. incarnation }; 4f's Q10, L2710–L2712); { #refuseSigner. node } has the voter's holder refuse the authority's key from now on and at every boot (L2410's rule through TS-0); and two broken variants that the oracle must catch, { #keepLeaseAcrossRestart. node } (the voter's next incarnation takes over its lease, L2401) and { #measureFromLastSending. node } (its holders measure a lease from its request's last sending, L2730).

Fetches (TM5's slice 5b2; §1.2 rules 4 and 5): fetch:node:home:at:replyTo: delivers a stager's fetch { rootOid. limit. leastRevision } to a replica of the object's home as a caller's delivery travels (#deliver, the inbox), and the replica answers it at once from its applied state, leader or follower, outside its queue (TesseraHome answerFetch:); an answer with objects is signed on its way back by the voter's machine (reply:delivery:replica:incarnation:), with its credential as a replica of each group whose voter it hosts (supplierCredentialOf:home:, issued as the identity authority issues one at initialization, under TS-0), its statement naming the supplier's group. A fetch is no caller's invocation: the history notes none of it (note:of:). A home's own staging fetches the same way (TM5's slice 5b3): fetch:home:token:supplier:replica:incarnation: carries a replica's fetch to the replica of the fetched object's home on the stager's own machine — or, for a fetch made again after suppliers declined it for lagging the revision it names, on the machine that many places after it, from the first again past the last (TM5's slice 5e2b; fetch:home:token:replica:incarnation: is the turn 0) —, and the answer reaches the stager as { #fetched. replica. incarnation. answer. token } (answerCaller:), which the replica takes as worldFetched:token:; a fetch for a home with no replica there is lost, as one to a supplier that does not answer, and so is every fetch to a replica a script silenced ({ #silenceSupplier. node. home }, until { #answerFetches. node. home }; silent; TM5's slice 5b3b), whose stagers' deadlines then end their stagings. groupOf:replyTo: answers the number of the group the static directory places a home in, which a stager checks a supplier's role and statement against. Two further suppliers of §1.2 rule 6's 'Bytes and time are two bounds' (TM5's slice 5d1): a slow one ({ #slowSupplier. node. home. ticks. bytes }, slow; ticks 0 ends it), whose answer that carries more than bytes bytes of members arrives that many ticks later than the network's delay (slownessOf:answer:) — an answer with no members, as a probe's is, comes at once —, and one that signs one member to a reply ({ #signEach. node. home. aBoolean }, signsEach), the fetches to which carry #eachSigned as a fourth element, so that the replica answers with the root alone and the rest omitted (TesseraHome answerFetch:). A script may hold back the fetches of one object ({ #holdFetchesOf. oid }, until { #releaseFetchesOf. oid }; heldFetches; TM5's slice 5e5c, §7.2 L2311: of two fetches of an attempt, one answered at once and the other later): a stager's fetch of that root is noted as sent and waits before it travels, and the release sends every one that waits, in the order they were made, each after the network's delay. fetchLog lists every stager's fetch, sent or lost, and the arrival of every answer — { time. #fetch. delivery. supplier. root. limit. leastRevision }, { time. #lost. nil. supplier. root. limit. leastRevision } and { time. #reply. delivery. members } (fetches; the revision the fetch names, 0 for none, since TM5's slice 5e6) —, from which a run reports the reply times it used; readingOf:replyTo: answers a voter's timer to its replicas' log ports, from which a leader measures how long a staging place is held (TesseraWorldLogPort reading).

Several groups over the same machines (TM5's slice 5c; T50): spawnSeed:groups:voters:timing:delays: hosts a number of groups of perGroup voters each on perGroup machines, every machine one voter of each group. The voters are numbered on from group to group — group g's are (g − 1) × perGroup + 1 to g × perGroup (votersOfGroup:, groupOfVoter:) —, voter v runs on machine ((v − 1) mod perGroup) + 1 (machineOf:, voterOf:group:), and every key that names a node — a voter, its store, incarnation, timer and faults, a replica's { node. home } — names a voter. A voter's peers are its group's voters, its log entries carry its group's name (groupNames: 'group-sim' for the first, as every world had before, then 'group-sim-2' and on; groupNumberOf:), and it runs a replica of each home open in its group (homesOfGroup:, groupOfHome:). A stager's fetch travels between groups as within one, to the voter of the fetched home's group on the stager's machine (or on the machine its turn places after it, above), lost where that voter is down. leadersOfGroup: answers a group's leaders, leaders every group's. The leases are the first group's, the one group the identity authority's genesis names (TesseraAuthority leaseFacts): a further group's voters boot without a fence, as TM2's did, which a run that hosts several groups states — a gate configuration beyond P0-default-24's one group. The inclusion lag is the first group's. The archive of compacted entries is kept by group, and the history of a run whose homes are open in more than one group names every such group, with its voters, its homes and its whole committed log (historyLines, the history format's version 4; TM5's follow-up slice 5j).

Observations of publication (TM5's slices 5e1 and 5e2; §2.3): observe:home:token:replica:incarnation: carries a staging replica's request for observations of publication, a TesseraObservationRequest, to the replica of the object's home on its group's leader — of the highest term, where two voters think they lead —, a delivery as a caller's travels; the replica's machine gives the answer its credential on the way back (reply:delivery:replica:incarnation:), and the answer reaches the stager as { #observed. replica. incarnation. answer. token } (answerCaller:), which the replica takes as worldObserved:token:. While the group has no leader the request waits, and goes to the next leader the group elects (sendHeldObservations, at each #leader notice). observing keeps each request on its way or held, by its delivery, with the replica it went to, nil while it waits for a leader: the crash of that replica's voter, or the delivery lost on its way (note:of:), closes the request's channel, which the stager hears as the answer #closed (closeObservation:), so that it sends the request again; an answer that comes after its channel closed is lost; a redirect from a replica that no longer leads reaches the stager as any answer does. observationLog lists { time. #request. delivery. replica. oids }, { time. #held. delivery. home. oids }, { time. #lost. delivery. home. oids } for a home not open here, { time. #answer. delivery } and { time. #closed. delivery }. The history notes none of it. A script may hold a home's observations back ({ #holdObservations. home }, until { #releaseObservations. home }; heldObservations; TM5's slice 5e5b, §7.2 L2309): from then on a request for observations of that home waits as one does for a leader, noted #held, and the release sends every request that waits, in the order the requests were made (sendHeldObservations); a request on its way when the hold begins goes on.

Slow entries (TM5's slice 5e3a; §7.2 L2261, L2318: a group's entries slower than the staging deadline while its suppliers answer fetches at once): { #slowAcks. node. ticks } has every acknowledgment the voter sends (#appended) take ticks longer than the network's delay from now on, ticks 0 ending it (slowAcks). Its heartbeats and votes are not slowed, so no election follows; a leader whose followers are all slowed commits each entry no sooner than ticks after it appends it, while every replica answers a fetch at once from its applied state.

Renewals and a rise of the floor (TM5's slice 5e4b; §6.5.3; §1.2 rule 5, 'When the floor refuses one'): { #renew. node } has the node's machine sign what its replicas supply and answer under a credential of the next epoch from then on (supplierCredentialOf:home:, at the epoch TesseraWorldLeases epochOfMachine: gives), { #renew. #authority } renews the authority's credential for its lookup answers, and { #raiseFloor. identities } has the issuer sign its next floor, revoking those credential identities, and puts it on the way to every replica that is up as { #floor. replica. incarnation. bytes }, which the replica's home takes (TesseraHome worldRaiseFloor:, raiseFloor:); the lease holders keep their floors, and a replica that boots later starts from its configuration's (TesseraWorldLeases raiseFloorRevoking:).

The test journal and recipient of NonProduction mode (TM6's slice 6h; §6.4.1, §6.4.2, §6.4.5): told to use them (useDispatch:seed:, the recipient #idempotent, #nonIdempotent or #seenBeforeCreate), a world holds a TesseraWorldDispatch (dispatch), which keeps a TesseraTestJournal and a TesseraTestRecipient as the world's own objects — mutable, they never cross to the test —, kept across every crash and restart of the homes, as a journal outside image rollback is. A leader's request to either (its port's wantDispatch:, carried by wantDispatch:replica:incarnation:) arrives after a network delay from the component's own seeded generator ({ #dispatchCall. replica. incarnation. request. sent }), is performed there and noted in the world's log for the history ({ time. #dispatch. home. target. operation. arguments. answer }, the format's journal and recipient events, version 9; a call to the recipient with its attempt and the time it was sent, version 12), and its answer goes back after another delay ({ #dispatched. replica. incarnation. { token. answer } }, worldDispatched:). Faults are events: { #journal. #unavailable } and #available, #loseReply and #ambiguous for the next answer, the same for { #recipient. ... }, { #recipient. #crashBetweenSeenAndCreate } for the defect's recipient, and { #reconcile. effectId. #resolve or #another }, the test as the operator (§6.4.5 L1796). dispatchReport, journalRecordOf: and ordersOf: read the component for the cases. Without it a leader's requests go nowhere, as in Phase 0a.

Leaders that do not stay (TM6's slice 6d2b; §7.3 L2525 to L2530): a voter's timer starts at its boot base, 0 unless timerBase:node: set another while the voter was down (bootBaseOf:; a clock is { origin. reading. rate } and, once a base was set or the voter booted, { origin. reading. rate. bootBase }), so that each new leader's timer may start far above or far below the last one's without a running timer ever jumping, which a lease holder measuring on its voter's timer could not bear. A replica's wake runs on its voter's timer, as a real home's runs on the oscillator its timer reads (wake:incarnation:afterReading:token:, through tickOf:node:): before, a leader fast by the rate bound ticked a hundredth late by its own timer. The log notes each tick a leader appends, { time. node. #tickProposed. home. index. term. reading }, and a voter's timer reading whenever it steps down, stops or crashes, { time. node. #reading. reading }, from which a run reads each term's waiting tail on the leader's own timer (TesseraChurnCase tails). A delayed anchor (§7.3 L2532 to L2537): { #holdOnProposal. code. kind. ticks } arms a hold that starts as the first group's leader appends an entry whose record's code is code — 76 for a session's compaction (SRT), 73 for an inclusion record (INC) —: every other voter of the group has its validation stalled for ticks (kind #validation: no majority holds the entry eligible until then, a late commit), or its acknowledgments slowed by ticks for that long (#acks: a majority holds it eligible at once, and the leader learns of it ticks later, late knowledge), or its eligibility held from the entry's index on for that long while it votes, campaigns and may lead (#eligibility: L2537's late commit across a change of leader, no majority holding the entry or any after it eligible in its term or the next; TesseraRaftNode holdEligibilityFrom:, lifted by the event { #releaseEligibility. node. incarnation }, endEligibilityHold:; TM6's slice 6n). holds keeps the armed ones by code until they fire, once each, and the log notes { time. #fault. #holdOnProposal. code. index. kind } as one fires (fireHoldFor:payload:at:).

A group restored from a backup (TM9's slice 9d; §6.4.3): restore:homes:storages:at:quota: begins my first group from a TesseraBackup in place of start, in a later recovery lineage, my time going on from that of the old lineage's world, which runs beside me over the same authority. A TesseraWorldRestoration (restoration) shows the voters' storages to the authority until the lineage is in service, and each statement of the fences that comes back goes to every replica of the voter as { #fences. replica. incarnation. bytes } (TesseraHome worldFences:); { #withholdFences. aBoolean } loses those statements. backupFrom: makes a backup of my first group from a voter's store."
Class {
	#name : #TesseraWorld,
	#superclass : #IdentityObject,
	#instVars : [ 'time', 'events', 'random', 'timing', 'delays', 'groupNames', 'perGroup', 'voters', 'stores', 'nodes', 'incarnations', 'groups', 'horizon', 'runReply', 'busy', 'log', 'configuration', 'homes', 'pending', 'deliveries', 'nextDelivery', 'dropped', 'history', 'inboxes', 'clocks', 'seen', 'unincluded', 'lags', 'leases', 'handled', 'suspended', 'archive', 'furthest', 'configurations', 'homeOrder', 'directory', 'silent', 'slow', 'signsEach', 'fetches', 'observing', 'observationLog', 'slowAcks', 'deferred', 'heldObservations', 'heldFetches', 'dispatch', 'holds', 'lost', 'paused', 'once', 'restoration', 'settled' ],
	#category : 'Tessera-Simulation'
}

{ #category : #'instance creation' }
TesseraWorld class >> newActorBehaviour: anArray [
	"anArray is { seed. voters. timing. delays }, or { seed. voters. timing. delays. groups } for several groups of that many voters each (TM5's slice 5c): timing { electionMin. electionMax. heartbeat. batch } and delays { min. max }, in simulated ticks. My voters' stores and the journals are mine, so no image carries me (TesseraImageGuard)."
	^ TesseraImageGuard standIn: (self new
		setSeed: anArray first
		groups: (anArray size > 4 ifTrue: [ anArray at: 5 ] ifFalse: [ 1 ])
		voters: (anArray at: 2)
		timing: (anArray at: 3)
		delays: (anArray at: 4))
]

{ #category : #'instance creation' }
TesseraWorld class >> spawnSeed: aSeed voters: aCount [
	"A world of aCount voters with the port's default timing: elections after 150 to 300 ticks, heartbeats every 50, messages taking 1 to 10."
	^ (Actor spawn: self with: (ActorSpec build: [ :spec |
		spec
			name: 'tessera world';
			arguments: { aSeed. aCount. #(150 300 50 64). #(1 10) } asReadOnlyCopy ])) reference
]

{ #category : #running }
TesseraWorld >> boot: aNode [
	"A voter's process starts over its store: a new incarnation, a follower of its group with an election deadline, its timer started again at its rate from its boot base (0 unless timerBase:node: set one before; TM6's slice 6d2b), its lease holder as its fence when the world holds leases and the voter is the first group's, whose leases the identity authority grants (TesseraWorldLeases boot:node:incarnation:; TM5's slice 5c), and its replica of every home open in its group, which catches up as the log commits."
	| number incarnation node actions |
	number := self groupOfVoter: aNode.
	incarnation := (incarnations at: aNode ifAbsent: [ 0 ]) + 1.
	incarnations at: aNode put: incarnation.
	clocks at: aNode put: { time. self bootBaseOf: aNode. (clocks at: aNode ifAbsent: [ #(0 0 1) ]) at: 3. self bootBaseOf: aNode }.
	node := TesseraRaftNode id: aNode peers: ((self votersOfGroup: number) reject: [ :each | each = aNode ]) group: (groupNames at: number) store: (stores at: aNode) incarnation: incarnation timing: timing.
	node isToldOfLosses: once.
	nodes at: aNode put: node.
	(leases notNil and: [ number = 1 ]) ifTrue: [ leases boot: aNode node: node incarnation: incarnation ].
	restoration ifNotNil: [ restoration boot: aNode ].
	(self homesOfGroup: number) do: [ :each | self spawnHome: each on: aNode ].
	actions := OrderedCollection new.
	node start: time random: random into: actions.
	self perform: actions from: aNode
]

{ #category : #network }
TesseraWorld >> canReach: aNode from: anotherNode [
	"Whether a message passes to aNode: both ends up, the way from the other one whole (#lose) and, under a partition, both in one group."
	((self isUp: aNode) and: [ self isUp: anotherNode ]) ifFalse: [ ^ false ].
	(lost includes: anotherNode * 1000 + aNode) ifTrue: [ ^ false ].
	groups ifNil: [ ^ true ].
	^ groups anySatisfy: [ :each | (each includes: aNode) and: [ each includes: anotherNode ] ]
]

{ #category : #faults }
TesseraWorld >> crash: aNode [
	"The voter's process ends, every replica on it and its lease holder with it: its store keeps what it acknowledged; a proposal waiting at one of its replicas is answered #crashed, which ends the abandoned replica's turn without effect, and what was put off for it comes a tick later, to be dropped there (releasePutOff:), the deliveries waiting for them are lost, the channel of every request for observations they hold closes (closeObservation:; TM5's slice 5e2), and the baton, if one of them held it, is free. A voter that was up is noted with its timer's reading as it ends, { time. node. #reading. reading } (perform:from:; TM6's slice 6d2b)."
	| replicas |
	(nodes at: aNode ifAbsent: [ nil ]) ifNotNil: [ :node |
		log add: { time. aNode. #reading. self readingOf: aNode }.
		node crash ].
	nodes removeKey: aNode ifAbsent: [ nil ].
	replicas := homeOrder collect: [ :each | self replicaOf: aNode home: each ].
	replicas do: [ :each | homes removeKey: each ifAbsent: [ nil ] ].
	leases ifNotNil: [ leases crash: aNode ].
	replicas do: [ :each |
		paused removeKey: each ifAbsent: [ nil ].
		(pending removeKey: each ifAbsent: [ nil ]) ifNotNil: [ :proposal | (SharedQueue on: (proposal at: 3)) nextPut: #crashed ].
		self releasePutOff: each.
		self loseInboxOf: each ].
	((observing keys select: [ :id | (observing at: id) notNil and: [ (observing at: id) first = aNode ] ]) asArray sorted: [ :a :b | a <= b ]) do: [ :id | self closeObservation: id ].
	(busy notNil and: [ busy first = aNode ]) ifTrue: [ busy := nil ]
]

{ #category : #network }
TesseraWorld >> deliver: anEvent [
	"A message between voters, lost when its link is cut or its destination down when it arrives."
	| from to actions |
	from := anEvent at: 2.
	to := anEvent at: 3.
	(self canReach: to from: from) ifFalse: [ ^ self ].
	leases ifNotNil: [ leases advance: to ].
	actions := OrderedCollection new.
	(nodes at: to) receive: (anEvent at: 4) from: from at: time random: random into: actions.
	self perform: actions from: to
]

{ #category : #faults }
TesseraWorld >> fault: aFault at: aTime [
	"Schedule a fault: { #crash. node }, { #restart. node }, { #partition. groups }, { #lose. node. another }, { #heal }."
	^ events add: { #fault. aFault } at: aTime
]

{ #category : #events }
TesseraWorld >> fire: anEvent [
	"A voter's timer, for the incarnation that set it."
	| node actions |
	node := nodes at: (anEvent at: 2) ifAbsent: [ nil ].
	(node notNil and: [ (incarnations at: (anEvent at: 2)) = (anEvent at: 3) ]) ifFalse: [ ^ self ].
	leases ifNotNil: [ leases advance: (anEvent at: 2) ].
	actions := OrderedCollection new.
	node timeout: time random: random into: actions.
	self perform: actions from: (anEvent at: 2).
	self proposePausedOn: (anEvent at: 2)
]

{ #category : #events }
TesseraWorld >> handle: anEvent [
	(self putOffForSuspension: anEvent) ifTrue: [ ^ self ].
	anEvent first = #net ifTrue: [ ^ self deliver: anEvent ].
	anEvent first = #timer ifTrue: [ ^ self fire: anEvent ].
	anEvent first = #fault ifTrue: [ ^ self inject: anEvent last ].
	anEvent first = #deliver ifTrue: [ ^ self hand: anEvent ].
	anEvent first = #serve ifTrue: [ ^ self serveAgain: (anEvent at: 2) ].
	anEvent first = #reply ifTrue: [ ^ self answerCaller: anEvent ].
	anEvent first = #apply ifTrue: [ ^ self notify: (anEvent at: 2) applyThrough: (anEvent at: 3) ].
	anEvent first = #arm ifTrue: [ ^ self arm: (anEvent at: 3) at: (anEvent at: 2) ].
	anEvent first = #answer ifTrue: [ ^ self answerHome: anEvent ].
	anEvent first = #led ifTrue: [ ^ self tellHome: anEvent selector: #worldLed arguments: #() ].
	anEvent first = #wake ifTrue: [ ^ self tellHome: anEvent selector: #worldWake: arguments: { anEvent at: 4 } ].
	anEvent first = #rangeGrant ifTrue: [ ^ self tellHome: anEvent selector: #worldRangeGranted: arguments: { anEvent at: 4 } ].
	anEvent first = #certificationGrant ifTrue: [ ^ self tellHome: anEvent selector: #worldCertified: arguments: { anEvent at: 4 } ].
	anEvent first = #dispatched ifTrue: [ ^ self tellHome: anEvent selector: #worldDispatched: arguments: { anEvent at: 4 } ].
	anEvent first = #fetched ifTrue: [ ^ self tellHome: anEvent selector: #worldFetched:token: arguments: { anEvent at: 4. anEvent at: 5 } ].
	anEvent first = #observed ifTrue: [ ^ self tellHome: anEvent selector: #worldObserved:token: arguments: { anEvent at: 4. anEvent at: 5 } ].
	anEvent first = #lookedUp ifTrue: [ ^ self tellHome: anEvent selector: #worldLookedUp:token: arguments: { anEvent at: 4. anEvent at: 5 } ].
	anEvent first = #floor ifTrue: [ ^ self tellHome: anEvent selector: #worldRaiseFloor: arguments: { anEvent at: 4 } ].
	anEvent first = #fences ifTrue: [ ^ self tellHome: anEvent selector: #worldFences: arguments: { anEvent at: 4 } ].
	anEvent first = #reconciled ifTrue: [ ^ self tellHome: anEvent selector: #worldOrdered: arguments: { anEvent at: 4 } ].
	(restoration notNil and: [ #(#showStorage #storageShown #fencesWord) includes: anEvent first ]) ifTrue: [ ^ restoration handle: anEvent ].
	anEvent first = #probe ifTrue: [ ^ self probe: (anEvent at: 3) at: (anEvent at: 2) ].
	anEvent first = #rate ifTrue: [ ^ self setRate: (anEvent at: 3) of: (anEvent at: 2) ].
	anEvent first = #checkpoint ifTrue: [ ^ self checkpointAt: (anEvent at: 2) ].
	anEvent first = #validate ifTrue: [ ^ self endStall: anEvent ].
	anEvent first = #releaseEligibility ifTrue: [ ^ self endEligibilityHold: anEvent ].
	(dispatch notNil and: [ anEvent first = #dispatchCall ]) ifTrue: [ ^ dispatch handle: anEvent ].
	(leases notNil and: [ #(#leaseRequest #leasePropose #leaseGrants #leaseGrant #leaseDue #rangeRequest #certificationRequest #lookupRequest) includes: anEvent first ]) ifTrue: [
		leases handle: anEvent.
		"As a node's loop does in the pass in which its lease comes: a tick that falls due later stands behind what waited, which names a revision that does not count it."
		^ anEvent first = #leaseGrant ifTrue: [ self proposePausedOn: (anEvent at: 2) ] ifFalse: [ self ] ].
	^ log add: { time. #unknownEvent. anEvent }
]

{ #category : #faults }
TesseraWorld >> inject: aFault [
	"{ #crash. node }, { #restart. node }, { #partition. groups }, { #lose. node. another } (every message of the first to the other is lost, those the other way pass; TM7's slice 7m), { #heal } (every link whole again), { #corrupt. node. index } (storage hands back other bytes for an acknowledged entry, §2.1), { #rebuild. node } (a stopped voter rebuilt from its peers: its process ends, its log is emptied under its identity, and it boots and catches up), { #diverge. node. oid } (the applied version of an object in the node's replica of the home opened first no longer matches, as a diverged replica's would), { #withhold. node. aBoolean } (§7.3: the node's checkpoint storage taken away, or given back), { #damageCheckpoint. node } (storage hands back other bytes for every copy it holds), { #delayRecord. node } and { #writeRecord. node } (the voter's record of eligibility does not reach its disk from now on, so that a crash loses it, or has reached it after all; §7.6 L2714, L2715), { #recordUnvalidated. node } (a broken voter's record, written before it validated; L2716), { #writeLaterVote. node } (a term and a vote that no validation covers; L2738), { #suspend. node. ticks } (the voter's machine suspended: its events put off to the resume, its timer counting on; §7.6 L2723), { #stallValidation. node. ticks } (its validation deferred for a while; 4f's Q10), { #silenceSupplier. node. home } and { #answerFetches. node. home } (the node's replica of the home answers no stager's fetch from now on, each lost, or answers them again; §1.2 rule 6, a supplier that does not answer; TM5's slice 5b3b), { #slowSupplier. node. home. ticks. bytes } (from now on the replica's answer to a stager's fetch that carries more than bytes bytes of members arrives ticks later than the network's delay — an answer with no members, as a probe's is, comes at once —, ticks 0 ending it; §1.2 rule 6, 'Bytes and time are two bounds'; TM5's slice 5d1), { #signEach. node. home. aBoolean } (the replica's machine signs one member to a reply, or a whole reply again: the replica answers a fetch with its root alone and the rest omitted; TM5's slice 5d1), { #slowAcks. node. ticks } (every acknowledgment the voter sends takes ticks more than the network's delay from now on, ticks 0 ending it: its group's entries slower than the staging deadline while its suppliers answer at once; §7.2 L2261, L2318; TM5's slice 5e3a), { #holdOnProposal. code. kind. ticks } (a hold armed for the next entry the first group's leader appends whose record's code is code: the other voters' validation stalled, #validation, their acknowledgments slowed, #acks, or their eligibility held from that entry on while they vote and may lead, #eligibility, for ticks from then; §7.3 L2532 to L2537; TM6's slices 6d2b and 6n; fireHoldFor:payload:at:), { #holdObservations. home } and { #releaseObservations. home } (every request for observations of the home made from now on waits, as one waits for a leader, and the release sends every request that waits; §7.2 L2309; TM5's slice 5e5b) and { #holdFetchesOf. oid } and { #releaseFetchesOf. oid } (every stager's fetch of that root made from now on is noted as sent and waits before it travels, and the release sends every one that waits, in the order they were made, each after the network's delay; §7.2 L2311; TM5's slice 5e5c). With a test journal and recipient (TesseraWorldDispatch; TM6's slice 6h): { #journal. #unavailable | #available | #loseReply | #ambiguous } and the same for #recipient (§6.4.5 L1793–L1795), { #recipient. #crashBetweenSeenAndCreate } (the defect's recipient stops after marking an ID seen; §7.6 L2673), { #reconcile. effectId. #resolve | #another } (the test as the operator, L1796) and { #forget. effectId } (the journal loses the effect and the registration naming it, failing its assumption: §6.3; §6.4.1 L1631; TM6's slice 6m). Under leases (TM4's slice 4f3; TesseraWorldLeases): { #authority. #stop } and { #authority. #start } (the identity authority's process ends, and starts again on its journal), { #authorityRate. aRate } (the authority's clock runs at aRate from now, §7.6 L2723), { #withholdGrant. node. aBoolean } (the grants given out to the node lost from now on, or no longer), { #withholdRanges. aBoolean } (the authority answers no request for a range, while it goes on granting leases; TM4's slice 4f5, L2427), { #refuseSigner. node } (its holders refuse the authority's key, L2410), { #withholdLookups. aBoolean } (the authority answers no lookup, which it holds, or answers those held; §7.2 L2302; TM5's slice 5e4a), { #lookupAnsweredBy. node } (the node's machine answers lookups in the authority's place, under its own credential, nil the authority again; L2295), { #renew. node } (the node's machine — or the authority's, node #authority, for its lookups — holds a credential of the next epoch from now on; TM5's slice 5e4b) and { #raiseFloor. identities } (the issuer's next floor, revoking the credential identities given besides those revoked before, handed to every replica of every home on a voter that is up: raiseFloor:; §7.2 L2294, L2324; TM5's slice 5e4b), and the broken variants { #keepLeaseAcrossRestart. node } (L2401) and { #measureFromLastSending. node } (L2730)."
	log add: { time. #fault } , aFault.
	aFault first = #crash ifTrue: [ ^ self crash: (aFault at: 2) ].
	aFault first = #restart ifTrue: [ ^ self boot: (aFault at: 2) ].
	aFault first = #partition ifTrue: [ ^ groups := aFault at: 2 ].
	aFault first = #lose ifTrue: [ ^ lost add: (aFault at: 2) * 1000 + (aFault at: 3) ].
	aFault first = #heal ifTrue: [
		lost := Set new.
		^ groups := nil ].
	aFault first = #corrupt ifTrue: [ ^ (stores at: (aFault at: 2)) damageEntry: (aFault at: 3) payload: #[0] ].
	aFault first = #withhold ifTrue: [ ^ (stores at: (aFault at: 2)) withholdCheckpoints: (aFault at: 3) ].
	aFault first = #damageCheckpoint ifTrue: [ ^ (stores at: (aFault at: 2)) damageCheckpoint ].
	aFault first = #delayRecord ifTrue: [ ^ (stores at: (aFault at: 2)) delayRecord ].
	aFault first = #writeRecord ifTrue: [ ^ (stores at: (aFault at: 2)) writeDelayedRecord ].
	aFault first = #recordUnvalidated ifTrue: [ ^ (stores at: (aFault at: 2)) recordUnvalidated ].
	aFault first = #writeLaterVote ifTrue: [ ^ (stores at: (aFault at: 2)) writeLaterVote ].
	aFault first = #diverge ifTrue: [ | replica |
		replica := self replicaOf: (aFault at: 2) home: self firstHome.
		((homes includesKey: replica) and: [ self isUp: (aFault at: 2) ]) ifFalse: [ ^ self ].
		busy := replica.
		^ (homes at: replica) send: #worldDiverge: withArguments: { aFault at: 3 } asReadOnlyCopy ].
	(restoration notNil and: [ aFault first = #withholdFences ]) ifTrue: [ ^ restoration withhold: (aFault at: 2) ].
	aFault first = #rebuild ifTrue: [
		self crash: (aFault at: 2).
		(stores at: (aFault at: 2)) rebuild.
		^ self boot: (aFault at: 2) ].
	aFault first = #suspend ifTrue: [ ^ suspended at: (aFault at: 2) put: time + (aFault at: 3) ].
	aFault first = #stallValidation ifTrue: [
		(nodes at: (aFault at: 2) ifAbsent: [ ^ self ]) deferValidation: true.
		^ self schedule: { #validate. aFault at: 2. incarnations at: (aFault at: 2) } after: (aFault at: 3) ].
	aFault first = #silenceSupplier ifTrue: [ ^ silent add: (self replicaOf: (aFault at: 2) home: (aFault at: 3)) ].
	aFault first = #answerFetches ifTrue: [ ^ silent remove: (self replicaOf: (aFault at: 2) home: (aFault at: 3)) ifAbsent: [ nil ] ].
	aFault first = #slowSupplier ifTrue: [
		(aFault at: 4) = 0 ifTrue: [ ^ slow removeKey: (self replicaOf: (aFault at: 2) home: (aFault at: 3)) ifAbsent: [ nil ] ].
		^ slow at: (self replicaOf: (aFault at: 2) home: (aFault at: 3)) put: { aFault at: 4. aFault at: 5 } ].
	aFault first = #signEach ifTrue: [
		(aFault at: 4) ifTrue: [ ^ signsEach add: (self replicaOf: (aFault at: 2) home: (aFault at: 3)) ].
		^ signsEach remove: (self replicaOf: (aFault at: 2) home: (aFault at: 3)) ifAbsent: [ nil ] ].
	aFault first = #slowAcks ifTrue: [
		(aFault at: 3) = 0 ifTrue: [ ^ slowAcks removeKey: (aFault at: 2) ifAbsent: [ nil ] ].
		^ slowAcks at: (aFault at: 2) put: (aFault at: 3) ].
	aFault first = #holdOnProposal ifTrue: [ ^ (holds ifNil: [ holds := Dictionary new ]) at: (aFault at: 2) put: { aFault at: 3. aFault at: 4 } ].
	aFault first = #holdObservations ifTrue: [ ^ heldObservations add: (aFault at: 2) ].
	aFault first = #releaseObservations ifTrue: [
		heldObservations remove: (aFault at: 2) ifAbsent: [ nil ].
		^ self sendHeldObservations ].
	aFault first = #holdFetchesOf ifTrue: [ ^ heldFetches at: (aFault at: 2) ifAbsentPut: [ OrderedCollection new ] ].
	aFault first = #releaseFetchesOf ifTrue: [
		^ (heldFetches removeKey: (aFault at: 2) ifAbsent: [ #() ]) do: [ :each |
			self schedule: { #deliver. each first. each last } after: (delays first + (random nextBelow: delays last - delays first + 1)) ] ].
	(dispatch notNil and: [ #(#journal #recipient) includes: aFault first ]) ifTrue: [ ^ dispatch fault: aFault ].
	(dispatch notNil and: [ aFault first = #reconcile ]) ifTrue: [ ^ dispatch reconcile: (aFault at: 2) as: (aFault at: 3) ].
	(dispatch notNil and: [ aFault first = #forget ]) ifTrue: [ ^ dispatch forget: (aFault at: 2) ].
	leases isNil ifTrue: [ ^ self ].
	aFault first = #authority ifTrue: [ ^ leases authority: (aFault at: 2) ].
	aFault first = #authorityRate ifTrue: [ ^ clocks at: #authority put: { time. self authorityReading. aFault at: 2 } ].
	aFault first = #withholdGrant ifTrue: [ ^ leases withhold: (aFault at: 2) grants: (aFault at: 3) ].
	aFault first = #withholdRanges ifTrue: [ ^ leases withholdRanges: (aFault at: 2) ].
	aFault first = #refuseSigner ifTrue: [ ^ leases refuseSigner: (aFault at: 2) ].
	aFault first = #endLeases ifTrue: [ ^ leases endLeases ].
	aFault first = #withholdLookups ifTrue: [ ^ leases withholdLookups: (aFault at: 2) ].
	aFault first = #lookupAnsweredBy ifTrue: [ ^ leases answerLookupsAs: (aFault at: 2) ].
	aFault first = #renew ifTrue: [ ^ leases renew: (aFault at: 2) ].
	aFault first = #raiseFloor ifTrue: [ ^ self raiseFloor: (leases raiseFloorRevoking: (aFault at: 2)) ].
	aFault first = #keepLeaseAcrossRestart ifTrue: [ ^ leases broken: #keepLease at: (aFault at: 2) ].
	aFault first = #measureFromLastSending ifTrue: [ ^ leases broken: #fromLastSending at: (aFault at: 2) ]
]

{ #category : #network }
TesseraWorld >> isUp: aNode [
	^ (nodes at: aNode ifAbsent: [ nil ]) notNil
]

{ #category : #inspecting }
TesseraWorld >> leaders [
	"The voters that are up and lead, with their terms."
	^ ((voters select: [ :each | (self isUp: each) and: [ (nodes at: each) isLeader ] ]) collect: [ :each | { each. (nodes at: each) term } asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #inspecting }
TesseraWorld >> log [
	"What happened, for the reader: { time. node. notice... } and { time. #fault... }, read-only."
	^ (log collect: [ :each | each asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #inspecting }
TesseraWorld >> now [
	^ time
]

{ #category : #events }
TesseraWorld >> perform: someActions from: aNode [
	"What a voter asks for: messages on the network, timers, and notices — a commit answers the waiting proposals of its replicas and tells each to apply, a lost leadership answers each one's proposal #lost, an election tells each (#led) and sends the requests for observations that wait for a leader (sendHeldObservations; TM5's slice 5e2), a leader's checkpoint installed in place of entries is noted (#installed). A voter that becomes a follower or stops is noted with its timer's reading then, { time. node. #reading. reading }, so that a run can measure on the leader's own timer how long its term lasted (§7.3 'Leaders that do not stay'; TM6's slice 6d2b). An acknowledgment (#appended) of a voter whose acknowledgments a script slowed takes that many ticks more than the network's delay (slowAcks; TM5's slice 5e3a). When the world holds leases, the voter's holder is serviced last (TesseraWorldLeases service:) and the voter's reports are audited against what it validated (audit:from:)."
	someActions do: [ :each |
		each first = #send ifTrue: [ | delay |
			delay := delays first + (random nextBelow: delays last - delays first + 1).
			self schedule: { #net. aNode. each at: 2. each at: 3 } after: delay + (((each at: 3) first = #appended) ifTrue: [ slowAcks at: aNode ifAbsent: [ 0 ] ] ifFalse: [ 0 ]) ].
		each first = #timer ifTrue: [ events add: { #timer. aNode. incarnations at: aNode } at: (each at: 2) ].
		(#(#leader #follower #committed #stopped #installed #restored) includes: each first) ifTrue: [ log add: { time. aNode } , each ].
		(#(#follower #stopped) includes: each first) ifTrue: [ log add: { time. aNode. #reading. self readingOf: aNode } ].
		each first = #committed ifTrue: [
			self noteCommitted: (each at: 2) by: aNode.
			self committed: (each at: 2) on: aNode ].
		each first = #leader ifTrue: [
			(self replicasOf: aNode) do: [ :replica | self schedule: { #led. replica. incarnations at: aNode } after: 0 ].
			self sendHeldObservations ].
		each first = #follower ifTrue: [ (self replicasOf: aNode) do: [ :replica | self answerProposalOf: replica with: #lost ] ] ].
	leases ifNotNil: [
		leases service: aNode.
		leases audit: someActions from: aNode ]
]

{ #category : #running }
TesseraWorld >> pump [
	"Take the due events in order while nobody holds the baton, counting them (eventsHandled); once none is due by the horizon, the time is the horizon and the run is answered on the asker's queue (a SharedReference it handed over, read as a SharedQueue)."
	runReply ifNil: [ ^ self ].
	[ busy isNil and: [ events nextTime notNil and: [ events nextTime <= horizon ] ] ] whileTrue: [ | next |
		next := events next.
		time := next first.
		handled := handled + 1.
		self handle: next last ].
	busy isNil ifTrue: [ | reply |
		time := horizon.
		reply := runReply.
		runReply := nil.
		(SharedQueue on: reply) nextPut: #done ]
]

{ #category : #inspecting }
TesseraWorld >> roles [
	"{ node. role. term. commitIndex. lastIndex } of every voter that is up, as read-only Arrays, which cross to the asker; a voter whose store stopped it shows #stopped and no term, since its store hands back nothing."
	^ ((voters select: [ :each | self isUp: each ]) collect: [ :each | | node |
		node := nodes at: each.
		(node isStopped
			ifTrue: [ { each. #stopped. nil. node commitIndex. node store lastIndex } ]
			ifFalse: [ { each. node role. node term. node commitIndex. node store lastIndex } ]) asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #running }
TesseraWorld >> runUntil: aTime replyTo: aQueue [
	"Run the events due by aTime, then answer #done on aQueue."
	horizon := aTime.
	runReply := aQueue.
	self pump
]

{ #category : #events }
TesseraWorld >> schedule: anEvent after: aDelay [
	^ events add: anEvent at: time + aDelay
]

{ #category : #running }
TesseraWorld >> start [
	"Create the voters over fresh stores of 64 MiB each and start them; answer how many."
	^ self startWithQuota: 64 * 1024 * 1024
]

{ #category : #homes }
TesseraWorld >> openHome: aConfiguration replyTo: aQueue [
	"Open a home in its group (§1.1.2; several homes in one group since TM5's slice 5a2, several groups since 5c): record it in the static directory, in the group its configuration names, at placement generation 1, with the record of its first reservation of OIDs, the configuration's serials (TesseraDirectory record:group:serials:; TM5's slice 5a3; TESSERA v1.6, slice 5m: the records leaders route by), give every voter of that group that is up its replica of it, tell each of the group's stores the group's homes (TesseraMemoryStore homes:, so that a compaction keeps what each home still needs), and have the group's current leader's replica commit its creation; the root's reference comes back on aQueue once a run reaches it. Answered at once: #alreadyOpen for a home open already, #otherGroup for a configuration of a group I do not host, #refused when the directory refuses the home (past the profile's 64), #noLeader when no voter of the group leads. A voter that restarts later gets its replicas at its boot."
	| home number members leader id |
	home := aConfiguration home.
	(configurations includesKey: home) ifTrue: [ ^ (SharedQueue on: aQueue) nextPut: #alreadyOpen ].
	number := self groupNumberOf: aConfiguration group.
	number ifNil: [ ^ (SharedQueue on: aQueue) nextPut: #otherGroup ].
	[ directory record: home group: aConfiguration group serials: { aConfiguration lowSerial. aConfiguration highSerial } ] on: TesseraDirectoryRefused do: [ :e | ^ (SharedQueue on: aQueue) nextPut: #refused ].
	configurations at: home put: aConfiguration.
	homeOrder add: home.
	configuration ifNil: [ configuration := aConfiguration ].
	members := self votersOfGroup: number.
	members do: [ :each | (stores at: each ifAbsent: [ nil ]) ifNotNil: [ :store | store homes: (self homesOfGroup: number) ] ].
	members do: [ :each | (self isUp: each) ifTrue: [ self spawnHome: home on: each ] ].
	leader := (members detect: [ :each | (self isUp: each) and: [ (nodes at: each) isLeader ] ] ifNone: [ nil ]) ifNil: [ ^ (SharedQueue on: aQueue) nextPut: #noLeader ].
	id := self newDelivery: { aQueue. #open. nil. leader. home }.
	history add: { time. #invoke. id. leader. #open }.
	events add: { #deliver. self replicaOf: leader home: home. id } at: time
]

{ #category : #homes }
TesseraWorld >> store: aNode homes: someHomes [
	"Tell one voter's store its homes: for a case in which the nodes learn of a home one after the other, as they do where an operator adds it and starts them again in turn."
	(stores at: aNode) homes: someHomes.
	^ true
]

{ #category : #callers }
TesseraWorld >> newDelivery: anArray [
	"Record a delivery { reply queue. operation. request. node } under the next delivery number."
	nextDelivery := nextDelivery + 1.
	deliveries at: nextDelivery put: anArray.
	^ nextDelivery
]

{ #category : #callers }
TesseraWorld >> invoke: aRequest operation: aSelector node: aNode at: aTime replyTo: aQueue [
	"As invoke:operation:node:home:at:replyTo:, at the replica of the home opened first."
	^ self invoke: aRequest operation: aSelector node: aNode home: self firstHome at: aTime replyTo: aQueue
]

{ #category : #faults }
TesseraWorld >> dropReplyOf: anId [
	"The reply to delivery anId will be lost on its way: the caller never sees it."
	dropped add: anId.
	^ anId
]

{ #category : #faults }
TesseraWorld >> arm: aName node: aNode at: aTime [
	"At aTime, arm crash point aName in aNode's replica of the home opened first (#afterInstall, #beforeApply, #beforeReply)."
	^ events add: { #arm. self replicaOf: aNode home: self firstHome. aName } at: aTime
]

{ #category : #homes }
TesseraWorld >> hand: anEvent [
	"{ #deliver. replica. delivery }: the delivery reaches the replica, and is lost where its voter is down or the replica is not there. A free replica receives it at once, with whatever waited in its inbox, and holds the baton until it yields; while the replica's turn waits for its proposal the delivery waits in its inbox, and is received with the others that arrived meanwhile once that turn is over (yieldFrom:incarnation:more:); an opening is put off until then (putOff:for:)."
	| replica node id entry home |
	replica := anEvent at: 2.
	node := replica first.
	id := anEvent at: 3.
	entry := deliveries at: id.
	home := homes at: replica ifAbsent: [ nil ].
	(home notNil and: [ self isUp: node ]) ifFalse: [ ^ self note: { time. #undelivered. id. node } of: id ].
	(entry at: 2) = #open ifTrue: [
		(pending includesKey: replica) ifTrue: [ ^ self putOff: anEvent for: replica ].
		busy := replica.
		^ home send: #worldOpen: withArguments: { id } asReadOnlyCopy ].
	(self inboxOf: replica) add: id.
	(pending includesKey: replica) ifTrue: [ ^ self ].
	self serve: replica
]

{ #category : #callers }
TesseraWorld >> answerCaller: anEvent [
	"{ #reply. delivery. response }: the reply reaches its caller's queue, unless the script dropped it; the answer to a stager's fetch reaches the stager's replica as { #fetched. replica. incarnation. answer. token } (fetch:home:token:replica:incarnation:), its arrival noted in the fetch log as { time. #reply. delivery. members } (fetchLog; TM5's slice 5d1); the answer to a request for observations of publication as { #observed. replica. incarnation. answer. token }, unless its channel closed first (observe:home:token:replica:incarnation:, closeObservation:; TM5's slice 5e2)."
	| entry |
	entry := deliveries at: (anEvent at: 2).
	(dropped includes: (anEvent at: 2)) ifTrue: [ ^ self note: { time. #dropped. anEvent at: 2 } of: (anEvent at: 2) ].
	self note: { time. #reply. anEvent at: 2. anEvent at: 3 } of: (anEvent at: 2).
	((entry at: 1) isArray and: [ (entry at: 1) first = #observer ]) ifTrue: [
		(observing includesKey: (anEvent at: 2)) ifFalse: [ ^ self ].
		observing removeKey: (anEvent at: 2).
		observationLog add: { time. #answer. anEvent at: 2 }.
		^ self schedule: { #observed. (entry at: 1) at: 2. (entry at: 1) at: 3. anEvent at: 3. (entry at: 1) at: 4 } after: 0 ].
	(entry at: 1) isArray ifTrue: [
		fetches add: { time. #reply. anEvent at: 2. ((anEvent at: 3) isKindOf: TesseraBundle) ifTrue: [ (anEvent at: 3) members size ] ifFalse: [ 0 ] }.
		^ self schedule: { #fetched. (entry at: 1) at: 2. (entry at: 1) at: 3. anEvent at: 3. (entry at: 1) at: 4 } after: 0 ].
	(SharedQueue on: (entry at: 1)) nextPut: (anEvent at: 3)
]

{ #category : #homes }
TesseraWorld >> notify: aReplica applyThrough: anIndex [
	"Tell the replica that its voter's log committed through anIndex; it holds the baton while it applies. A replica whose turn waits for its proposal is told a tick after that proposal is answered (putOff:for:): it applies through its own entry in that turn."
	| home |
	home := homes at: aReplica ifAbsent: [ ^ self ].
	(self isUp: aReplica first) ifFalse: [ ^ self ].
	(pending includesKey: aReplica) ifTrue: [ ^ self putOff: { #apply. aReplica. anIndex } for: aReplica ].
	busy := aReplica.
	home send: #worldApplyThrough: withArguments: { anIndex } asReadOnlyCopy
]

{ #category : #faults }
TesseraWorld >> arm: aName at: aReplica [
	"Arm the crash point in the replica, which holds the baton while it does; a replica whose turn waits for its proposal is armed a tick after that proposal is answered (putOff:for:)."
	| home |
	home := homes at: aReplica ifAbsent: [ ^ self ].
	(pending includesKey: aReplica) ifTrue: [ ^ self putOff: { #arm. aReplica. aName } for: aReplica ].
	busy := aReplica.
	home send: #worldArm: withArguments: { aName } asReadOnlyCopy
]

{ #category : #homes }
TesseraWorld >> committed: anIndex on: aNode [
	"The voter committed through anIndex: the waiting proposal of each replica on it is answered — { index. term } when the entry at its index is still its own, #lost otherwise (also when the voter's store cannot hand it back) —, each replica is told to apply, and the entries committed for the first time are measured for the inclusion lag (noteCommitsThrough:on:)."
	(self replicasOf: aNode) do: [ :replica | | proposal |
		proposal := pending at: replica ifAbsent: [ nil ].
		(proposal notNil and: [ proposal size = 3 and: [ anIndex >= proposal first ] ]) ifTrue: [ | own |
			own := [ ((nodes at: aNode) store entryAt: proposal first) term = (proposal at: 2) ] on: TesseraLogFault do: [ :e | e return: false ].
			self answerProposalOf: replica with: (own
				ifTrue: [ { proposal first. proposal at: 2 } asReadOnlyCopy ]
				ifFalse: [ #lost ]) ] ].
	self noteCommitsThrough: anIndex on: aNode.
	(self replicasOf: aNode) do: [ :replica | self schedule: { #apply. replica. anIndex } after: 0 ]
]

{ #category : #homes }
TesseraWorld >> answerProposalOf: aReplica with: aValue [
	"Answer the replica's waiting proposal as an event of its own, so that one replica holds the baton at a time. The proposal stays waiting — its replica still blocked — until that event delivers the answer, and is answered once."
	| proposal |
	proposal := pending at: aReplica ifAbsent: [ ^ self ].
	proposal size > 3 ifTrue: [ ^ self ].
	pending at: aReplica put: proposal , { aValue }.
	self schedule: { #answer. aReplica. incarnations at: aReplica first. proposal at: 3. aValue } after: 0
]

{ #category : #homes }
TesseraWorld >> answerHome: anEvent [
	"{ #answer. replica. incarnation. queue. value }: the replica's proposal answered — it waits no more, and holds the baton again; what was put off for it comes a tick later (releasePutOff:) —, unless its incarnation is gone."
	(self isCurrent: (anEvent at: 2) incarnation: (anEvent at: 3)) ifFalse: [ ^ self ].
	pending removeKey: (anEvent at: 2) ifAbsent: [ nil ].
	self releasePutOff: (anEvent at: 2).
	busy := anEvent at: 2.
	(SharedQueue on: (anEvent at: 4)) nextPut: (anEvent at: 5)
]

{ #category : #homes }
TesseraWorld >> isCurrent: aReplica incarnation: anIncarnation [
	"Whether a replica speaks for its voter's current incarnation, which is up and runs the replica."
	^ (self isUp: aReplica first) and: [ (incarnations at: aReplica first) = anIncarnation and: [ homes includesKey: aReplica ] ]
]

{ #category : #ports }
TesseraWorld >> leaderTermOf: aReplica incarnation: anIncarnation replyTo: aQueue [
	"The replica's voter's term when it leads, #notLeader otherwise; answered at once."
	| node |
	node := nodes at: aReplica first ifAbsent: [ nil ].
	(SharedQueue on: aQueue) nextPut: ((node notNil and: [ node isLeader ]) ifTrue: [ node term ] ifFalse: [ #notLeader ])
]

{ #category : #ports }
TesseraWorld >> leaderHintOf: aReplica replyTo: aQueue [
	"The leader the replica's voter last heard of, or nil."
	(SharedQueue on: aQueue) nextPut: ((nodes at: aReplica first ifAbsent: [ nil ]) ifNotNil: [ :node | node leader ])
]

{ #category : #ports }
TesseraWorld >> committedIndexOf: aReplica incarnation: anIncarnation replyTo: aQueue [
	"The replica's voter's commit index; answered at once."
	(SharedQueue on: aQueue) nextPut: ((nodes at: aReplica first ifAbsent: [ nil ]) ifNil: [ 0 ] ifNotNil: [ :node | node commitIndex ])
]

{ #category : #ports }
TesseraWorld >> yieldFrom: aReplica incarnation: anIncarnation [
	"The replica's turn is over (a turn that serves no queue)."
	self yieldFrom: aReplica incarnation: anIncarnation more: false
]

{ #category : #ports }
TesseraWorld >> crashedFrom: aReplica incarnation: anIncarnation [
	"A replica met an armed crash point: its voter's process ends here, every replica on it with it (its store keeps what it acknowledged), and the run goes on."
	(self isCurrent: aReplica incarnation: anIncarnation) ifFalse: [ ^ self pump ].
	log add: { time. #fault. #crashPoint. aReplica first }.
	self crash: aReplica first.
	self pump
]

{ #category : #inspecting }
TesseraWorld >> history [
	"What the callers sent and received: { time. #invoke. delivery. node. operation. request. home } (the home's opening { time. #invoke. delivery. leader. #open }), { time. #reply. delivery. response }, { time. #dropped. delivery }, { time. #undelivered. delivery. node }, read-only."
	^ (history collect: [ :each | each asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #inspecting }
TesseraWorld >> status [
	"{ time. the replica { node. home } that holds the baton, or nil. whether a run is under way. the replicas with a waiting proposal. pending events. the next event's time }, for the reader."
	^ { time. busy. runReply notNil. pending keys asArray asReadOnlyCopy. events size. events nextTime } asReadOnlyCopy
]

{ #category : #inspecting }
TesseraWorld >> homeOf: aNode [
	"As homeOf:home:, for the home opened first."
	^ self homeOf: aNode home: self firstHome
]

{ #category : #inspecting }
TesseraWorld >> recipientMode [
	"The kind of the run's test recipient, or nil where it has none (useDispatch:seed:)."
	^ dispatch ifNotNil: [ :each | each mode ]
]

{ #category : #inspecting }
TesseraWorld >> homeConfigurations [
	"Those of the first group's homes, in the order in which they opened, read-only."
	^ ((self homesOfGroup: 1) collect: [ :each | configurations at: each ]) asArray asReadOnlyCopy
]

{ #category : #inspecting }
TesseraWorld >> committedLog [
	"The first group's committed entries from the first, read-only (committedLogOfGroup:; TM5's slice 5c)."
	^ self committedLogOfGroup: 1
]

{ #category : #inspecting }
TesseraWorld >> historyLines [
	"The run as a history in the format of tessera/docs/history-format.md, one JSON line each, read-only: for the checker written apart (T27). Since TM6's slice 6o every run is written in the format's version 12, version 11's with the attempt and the time of sending of each call to the recipient (a deposed leader's packet that arrives late, §6.4.2 L1649) and shop-2's countOf:, enqueueMany: and keepItems: as requests; since slice 6m it was version 11, version 10's with the test's forget of an effect at the journal (a journal that does not know an item, §6.4.1 L1631) and an item's UnresolvedDelivery from Registered; since slice 6j it was version 10, version 9's with stock-1's two sales in one request (sellOneFor:andOneFor:); since slice 6h it was version 9, version 8's with the outbox's control transitions as entries and the leaders' calls to the test journal and recipient as events (outboxControl; journal, recipient); since slice 6d it was version 8, version 7's with the compaction of a run to a retired range as its own record (compactRange); since slice 6c it was version 7, version 6's with the closure of a certified range as its own record (closeRange); since slice tessera-checker-gaps it was version 6, version 5's with the identity authority's further reservations as events (noteReservation:); since slice 5q it was version 5, which names each group and each home, and carries each completion's dependency set (historyLinesOfVersion:). Until then a run of one home was written in version 2, one of several homes in one group in version 3 (TM5's slice 5a4), and one whose homes are open in more than one group in version 4 (TM5's follow-up slice 5j)."
	^ self historyLinesOfVersion: 12
]

{ #category : #homes }
TesseraWorld >> serve: aReplica [
	"Hand the replica every delivery of its inbox, { request. operation. delivery } in the order they arrived, and the baton."
	| batch |
	batch := ((self inboxOf: aReplica) collect: [ :each | | entry |
		entry := deliveries at: each.
		{ entry at: 3. entry at: 2. each } asReadOnlyCopy ]) asArray asReadOnlyCopy.
	inboxes removeKey: aReplica ifAbsent: [ nil ].
	busy := aReplica.
	(homes at: aReplica) send: #worldServe: withArguments: { batch } asReadOnlyCopy
]

{ #category : #homes }
TesseraWorld >> serveAgain: aReplica [
	"{ #serve. replica }: serve the replica again, for the groups that wait in its queue and the deliveries of its inbox; a replica whose turn waits for its proposal is served when that turn is over, and the deliveries to a replica whose voter is down are lost."
	((homes includesKey: aReplica) and: [ self isUp: aReplica first ]) ifFalse: [ ^ self loseInboxOf: aReplica ].
	(pending includesKey: aReplica) ifTrue: [ ^ self ].
	self serve: aReplica
]

{ #category : #homes }
TesseraWorld >> inboxOf: aReplica [
	^ inboxes at: aReplica ifAbsentPut: [ OrderedCollection new ]
]

{ #category : #homes }
TesseraWorld >> loseInboxOf: aReplica [
	"The deliveries waiting for a replica whose voter went down are lost."
	(inboxes removeKey: aReplica ifAbsent: [ #() ]) do: [ :each | self note: { time. #undelivered. each. aReplica first } of: each ]
]

{ #category : #ports }
TesseraWorld >> yieldFrom: aReplica incarnation: anIncarnation more: aBoolean [
	"The replica's turn is over: the baton is free, and the run goes on; the replica is served again at once where groups still wait in its queue (aBoolean) or deliveries in its inbox."
	(busy = aReplica and: [ self isCurrent: aReplica incarnation: anIncarnation ]) ifTrue: [
		busy := nil.
		(aBoolean or: [ (self inboxOf: aReplica) notEmpty ]) ifTrue: [ events add: { #serve. aReplica } at: time ] ].
	self pump
]

{ #category : #faults }
TesseraWorld >> probe: aBoolean at: aReplica [
	"A gate run's probe of the ledger alone: the replica schedules ticks as if something waited (aBoolean true), or not; it holds the baton while it does, a tick after its proposal is answered when its turn waits for one (putOff:for:)."
	| home |
	home := homes at: aReplica ifAbsent: [ ^ self ].
	(self isUp: aReplica first) ifFalse: [ ^ self ].
	(pending includesKey: aReplica) ifTrue: [ ^ self putOff: { #probe. aReplica. aBoolean } for: aReplica ].
	busy := aReplica.
	home send: #worldProbe: withArguments: { aBoolean } asReadOnlyCopy
]

{ #category : #faults }
TesseraWorld >> probe: aBoolean node: aNode at: aTime [
	"At aTime, have aNode's replica of the home opened first schedule ticks as if something waited, or stop (probe:at:)."
	^ events add: { #probe. self replicaOf: aNode home: self firstHome. aBoolean } at: aTime
]

{ #category : #timers }
TesseraWorld >> readingOf: aNode [
	"The node's timer in whole microseconds: its base, plus the simulated ticks since its origin, each a millisecond, times its rate."
	| clock |
	clock := clocks at: aNode.
	^ (clock at: 2) + ((time - clock first) * 1000 * (clock at: 3)) floor
]

{ #category : #timers }
TesseraWorld >> setRate: aRate of: aNode [
	"The node's timer goes on from its reading now at aRate; a node that is down starts at aRate from its boot base when it boots (bootBaseOf:)."
	(self isUp: aNode)
		ifTrue: [ clocks at: aNode put: { time. self readingOf: aNode. aRate. self bootBaseOf: aNode } ]
		ifFalse: [ clocks at: aNode put: { time. self bootBaseOf: aNode. aRate. self bootBaseOf: aNode } ]
]

{ #category : #homes }
TesseraWorld >> tellHome: anEvent selector: aSelector arguments: someArguments [
	"{ kind. replica. incarnation ... }: hand the replica the baton and send it aSelector, unless the incarnation is gone; a replica whose turn waits for its proposal is told a tick after that proposal is answered (putOff:for:), except a wake of the ledger's schedule, which goes to the waiting turn (wakeWaiting:token:; TM5's slice 5e5a)."
	| replica |
	replica := anEvent at: 2.
	(self isCurrent: replica incarnation: (anEvent at: 3)) ifFalse: [ ^ self ].
	(pending includesKey: replica) ifTrue: [
		(anEvent first = #wake and: [ self wakeWaiting: replica token: (anEvent at: 4) ]) ifTrue: [ ^ self ].
		^ self putOff: anEvent for: replica ].
	busy := replica.
	(homes at: replica) send: aSelector withArguments: someArguments asReadOnlyCopy
]

{ #category : #timers }
TesseraWorld >> timerRate: aRate node: aNode at: aTime [
	"At aTime, the node's timer runs at aRate times simulated time from then on (an exact number; above the profile's rate bound for §7.3's fast timer, which is outside the fault model)."
	^ events add: { #rate. aNode. aRate } at: aTime
]

{ #category : #ports }
TesseraWorld >> wake: aReplica incarnation: anIncarnation after: aDelay token: aToken [
	"A replica asks to be woken after aDelay simulated ticks with aToken (worldWake:); a wake for an incarnation that is gone by then is dropped."
	(self isCurrent: aReplica incarnation: anIncarnation) ifFalse: [ ^ self ].
	self schedule: { #wake. aReplica. anIncarnation. aToken } after: aDelay
]

{ #category : #ports }
TesseraWorld >> holdersOf: aReplica incarnation: anIncarnation replyTo: aQueue [
	"Who holds which verified checkpoint, as the replica's voter knows it (TesseraRaftNode holders); none for a replica whose incarnation is gone."
	(SharedQueue on: aQueue) nextPut: ((self isCurrent: aReplica incarnation: anIncarnation)
		ifTrue: [ (nodes at: aReplica first) holders ]
		ifFalse: [ #() ])
]

{ #category : #faults }
TesseraWorld >> checkpoint: aNode at: aTime [
	"As checkpoint:home:at:, for the home opened first."
	^ self checkpoint: aNode home: self firstHome at: aTime
]

{ #category : #faults }
TesseraWorld >> checkpointAt: aReplica [
	"The replica commits a checkpoint where its voter leads, holding the baton while it does; a tick after its proposal is answered when its turn waits for one (putOff:for:)."
	| home |
	home := homes at: aReplica ifAbsent: [ ^ self ].
	(self isUp: aReplica first) ifFalse: [ ^ self ].
	(pending includesKey: aReplica) ifTrue: [ ^ self putOff: { #checkpoint. aReplica } for: aReplica ].
	busy := aReplica.
	home send: #worldCheckpoint withArguments: #()
]

{ #category : #inspecting }
TesseraWorld >> bases [
	"{ node. base. used } of every voter's store, up or down: the index its log begins after (TM4's slice 4b2) and the bytes it holds (§2.4), read-only, so that they cross to the asker."
	^ (voters collect: [ :each | { each. (stores at: each) base. (stores at: each) used } asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #inspecting }
TesseraWorld >> noteCommitsThrough: anIndex on: aNode [
	"The inclusion lag (§1.5), measured as the first group first commits each entry (TM5's slice 5c: the indices are a group's, and the lag the first group's): a completion (entry type mutationCompletion) waits from now; an inclusion record (INC) ends the wait of every completion of its home that its cut covers, and the time each waited is kept. An entry the voter's store cannot hand back is not measured."
	(self groupOfVoter: aNode) = 1 ifFalse: [ ^ self ].
	anIndex > seen ifFalse: [ ^ self ].
	seen + 1 to: anIndex do: [ :i |
		([ (nodes at: aNode) store entryAt: i ] on: TesseraLogFault do: [ :e | e return: nil ]) ifNotNil: [ :entry |
			entry type = #mutationCompletion ifTrue: [ unincluded add: { i. time. entry home } ].
			entry type = #checkpointControl ifTrue: [ | fields |
				fields := [ TesseraTce decode: entry payload ] on: Error do: [ :e | e return: #(0) ].
				fields first = 73 ifTrue: [
					(unincluded select: [ :each | each first <= (fields at: 3) and: [ (each at: 3) = entry home ] ]) do: [ :each |
						lags add: time - (each at: 2).
						unincluded remove: each ] ] ] ] ].
	seen := anIndex
]

{ #category : #inspecting }
TesseraWorld >> inclusionLags [
	"{ the largest inclusion lag measured, in simulated ticks (milliseconds), or nil. how many were measured. how many completions still wait }, read-only: what every run of §7.3 measures and its report states (§1.5 'What is reported')."
	^ { lags isEmpty ifTrue: [ nil ] ifFalse: [ lags inject: 0 into: [ :most :each | most max: each ] ]. lags size. unincluded size } asReadOnlyCopy
]

{ #category : #running }
TesseraWorld >> startWithQuota: aByteCount [
	"Create the voters over fresh stores of aByteCount bytes each — Appendix A's Q, scaled, which a run must report — and start them; answer how many."
	voters do: [ :each |
		stores at: each put: (TesseraMemoryStore node: each quota: aByteCount).
		self boot: each ].
	^ voters size
]

{ #category : #inspecting }
TesseraWorld >> storage [
	"{ node. normal. reclamation. readiness. used. quota } of every voter's store: the bytes of its entries of each storage class after its base, as its voter counts them (TesseraStorageAccount bytesOfClass:, §2.4), the bytes it holds in all, its checkpoint copies with them, and its quota; nil in place of the counts for a voter that is down or whose store stopped it. Read-only, so that they cross to the asker."
	^ (voters collect: [ :each | | node store counts |
		node := nodes at: each ifAbsent: [ nil ].
		store := stores at: each.
		counts := node isNil
			ifTrue: [ #(nil nil nil) ]
			ifFalse: [ [ #(#normal #reclamation #readiness) collect: [ :class | node storageAccount bytesOfClass: class ] ]
				on: TesseraLogFault
				do: [ :e | e return: #(nil nil nil) ] ].
		({ each } , counts , { store used. store quota }) asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #leases }
TesseraWorld >> useAuthority: anAuthority seed: aSeed timing: someTiming [
	"Hold the voters' leases of fencing mechanism 3 from anAuthority, an identity authority actor (T41; TM4's slice 4f3), told before start: every voter booted from now on gets a lease holder as its fence (TesseraWorldLeases). The authority's clock is my #authority timer, from now at rate 1; someTiming { delayMin. delayMax. writeTicks. batchTicks } times its traffic, its delays drawn from a generator seeded from aSeed, apart from mine."
	clocks at: #authority put: { time. 0. 1 }.
	leases := TesseraWorldLeases world: self authority: anAuthority seed: aSeed timing: someTiming.
	^ true
]

{ #category : #timers }
TesseraWorld >> authorityReading [
	"The identity authority's clock, in microseconds: my #authority timer (useAuthority:seed:timing:)."
	^ self readingOf: #authority
]

{ #category : #timers }
TesseraWorld >> tickOf: aReading node: aNode [
	"The first simulated time at which the node's timer reads at least aReading (readingOf:'s inverse), never before now."
	| clock |
	clock := clocks at: aNode.
	^ (clock first + ((aReading - (clock at: 2)) / (1000 * (clock at: 3))) ceiling) max: time
]

{ #category : #leases }
TesseraWorld >> nodeAt: aNode [
	"The voter aNode while it is up, or nil."
	^ nodes at: aNode ifAbsent: [ nil ]
]

{ #category : #leases }
TesseraWorld >> incarnationOf: aNode [
	"The voter's latest incarnation, 0 before its first boot."
	^ incarnations at: aNode ifAbsent: [ 0 ]
]

{ #category : #inspecting }
TesseraWorld >> leaseStates [
	"{ node. live. remaining. request } of every voter's lease holder (TesseraWorldLeases leases); none without an authority."
	^ leases isNil ifTrue: [ #() ] ifFalse: [ leases leases ]
]

{ #category : #inspecting }
TesseraWorld >> leaseTraffic [
	"{ requests sent. transitions committed. grants given out } (TesseraWorldLeases traffic); nil without an authority."
	^ leases isNil ifTrue: [ nil ] ifFalse: [ leases traffic ]
]

{ #category : #inspecting }
TesseraWorld >> fenceViolations [
	"What the run's oracle found (TesseraWorldLeases violations): { time. node. kind. request } each; none without an authority."
	^ leases isNil ifTrue: [ #() ] ifFalse: [ leases violations ]
]

{ #category : #inspecting }
TesseraWorld >> validationCount [
	"How many validations the oracle checked; 0 without an authority."
	^ leases isNil ifTrue: [ 0 ] ifFalse: [ leases validationCount ]
]

{ #category : #inspecting }
TesseraWorld >> authorityLog [
	"The authority's refusals the world met (TesseraWorldLeases log); none without an authority."
	^ leases isNil ifTrue: [ #() ] ifFalse: [ leases log ]
]

{ #category : #inspecting }
TesseraWorld >> eventsHandled [
	"How many events I have taken (pump): the cost of simulated time (4f's Q4)."
	^ handled
]

{ #category : #'instance creation' }
TesseraWorld class >> spawnSeed: aSeed voters: aCount timing: aTiming delays: someDelays [
	"A world of aCount voters with Raft timing aTiming { electionMin. electionMax. heartbeat. batch } and network delays someDelays { min. max }, in simulated ticks: a test's choice, such as the lease cases' Raft × 100 (TM4's slice 4f3; T39), which its report states."
	^ (Actor spawn: self with: (ActorSpec build: [ :spec |
		spec
			name: 'tessera world';
			arguments: { aSeed. aCount. aTiming asArray asReadOnlyCopy. someDelays asArray asReadOnlyCopy } asReadOnlyCopy ])) reference
]

{ #category : #accessing }
TesseraWorld >> retainedVoters [
	"What every voter's store holds now, as a restoration reads the voters of a fenced lineage (TesseraRetainedVoter; §6.4.3; TM9's slice 9e1), asked while no run is under way."
	^ (voters collect: [ :each | TesseraRetainedVoter node: each store: (stores at: each) ]) asArray asReadOnlyCopy
]

{ #category : #setup }
TesseraWorld >> useStorages: someStorages [
	"After useAuthority:seed:timing:, before my voters boot: their lease requests name these storages (TesseraWorldLeases storages:), without which the authority takes nothing of theirs for kept after a fence (§6.4.3)."
	leases storages: someStorages
]

{ #category : #inspecting }
TesseraWorld >> termAndVoteOf: aNode [
	"The term and the vote on that voter's disk, asked while no run is under way."
	^ (stores at: aNode) termAndVote asReadOnlyCopy
]

{ #category : #restoration }
TesseraWorld >> backupFrom: aNode [
	"A backup of the first group (TesseraBackup; §6.4.3; TM9's slice 9d) through what its voter aNode knows to be committed, as a replica there makes it from the voter's store, asked while no run is under way."
	| issuer |
	issuer := TesseraCredential fromSigned: configuration credential.
	^ TesseraBackup of: (stores at: aNode) through: (nodes at: aNode) commitIndex deployment: issuer deployment lineage: configuration lineage group: leases groupNumber timeline: configuration timeline suite: issuer suiteNumber
]

{ #category : #restoration }
TesseraWorld >> restore: aBackup homes: someConfigurations storages: someStorages at: aTime quota: aByteCount [
	"In place of start, after useAuthority:seed:timing:, whose authority has fenced the lineage before: begin the first group from aBackup (§6.4.3, step 3; TM9's slice 9d). My time goes on from aTime, the time of the old lineage's world, so that the two may run side by side over one authority; each voter's store takes the state at the backup's end (TesseraBackup install:in:by:); someConfigurations are those of its homes in the new lineage, which my directory records at a placement generation above any of the old one's; and someStorages, 16 bytes a voter, are the storages that the authority confirmed the backup to. Then the voters start, none of them leased before the authority's wait has ended (TesseraWorldRestoration)."
	| copies |
	time := aTime.
	horizon := aTime.
	clocks at: #authority put: { aTime. aTime * 1000. 1 }.
	configuration := someConfigurations first.
	groupNames := { configuration group }.
	directory inLineage: configuration lineage.
	someConfigurations do: [ :each |
		directory record: each home group: each group serials: { each lowSerial. each highSerial }.
		configurations at: each home put: each.
		homeOrder add: each home ].
	copies := aBackup copiesAtMyEndFor: someConfigurations.
	restoration := TesseraWorldRestoration world: self leases: leases storages: someStorages.
	voters do: [ :each | | store |
		store := TesseraMemoryStore node: each quota: aByteCount.
		store attach: 0.
		aBackup install: copies in: store by: 0.
		store detach: 0.
		stores at: each put: store ].
	seen := aBackup description position first.
	voters do: [ :each | self boot: each ].
	^ voters size
]

{ #category : #restoration }
TesseraWorld >> reconcile: aHome by: aReport [
	"Hand a reconciliation's report about aHome (TesseraHome reconcileBy:) to it, as an order (order:by:)."
	^ self order: aHome by: (TesseraTce encode: { 1. aReport })
]

{ #category : #restoration }
TesseraWorld >> order: aHome by: someBytes [
	"Hand an operator's order for aHome (TesseraHome worldOrdered:) to every voter's replica; the leader's carries it out, and settled answers its result."
	(self votersOfGroup: 1) do: [ :each |
		(self isUp: each) ifTrue: [ self schedule: { #reconciled. self replicaOf: each home: aHome. incarnations at: each. someBytes } after: 0 ] ].
	^ true
]

{ #category : #restoration }
TesseraWorld >> settled: aResult [
	"A home's result of an order, { home. the order's digest. its bytes } (TesseraHome worldOrdered:)."
	settled := (settled ifNil: [ #() ]) asArray copyWith: aResult
]

{ #category : #restoration }
TesseraWorld >> settled [
	"Every such result so far."
	^ (settled ifNil: [ #() ]) asArray asReadOnlyCopy
]

{ #category : #restoration }
TesseraWorld >> storageOf: aNode [
	"The storage that the authority confirmed the voter's backup to, which its requests for leases name; nil in a world that was not restored."
	^ restoration ifNotNil: [ :its | its storageOf: aNode ]
]

{ #category : #restoration }
TesseraWorld >> restorationLog [
	"What the voters asked the authority for until their lineage was in service (TesseraWorldRestoration log)."
	^ restoration isNil ifTrue: [ #() ] ifFalse: [ restoration log ]
]

{ #category : #leases }
TesseraWorld >> storeOf: aNode [
	"The voter's store, which a crash keeps."
	^ stores at: aNode
]

{ #category : #leases }
TesseraWorld >> note: aNotice [
	"Add aNotice { time. kind ... } to my log (the oracle's #eligibleMajority)."
	log add: aNotice
]

{ #category : #inspecting }
TesseraWorld >> takeFenceViolations [
	"What the oracle found so far, which it then forgets (TesseraWorldLeases takeViolations): for a case that provokes violations and asserts them."
	^ leases isNil ifTrue: [ #() ] ifFalse: [ leases takeViolations ]
]

{ #category : #leases }
TesseraWorld >> authorityTiming: someTiming [
	"Time the authority's traffic from now by someTiming { delayMin. delayMax. writeTicks. batchTicks } (TesseraWorldLeases timing:); nothing without an authority."
	leases ifNotNil: [ leases timing: someTiming ].
	^ true
]

{ #category : #faults }
TesseraWorld >> putOffForSuspension: anEvent [
	"Whether anEvent is for a voter whose machine is suspended (or its home, or its holder), and so is put off to the resume, in order (§7.6 L2723); the voter's timer counts on meanwhile. A suspension that has ended is forgotten."
	| node resume |
	suspended isEmpty ifTrue: [ ^ false ].
	node := self nodeOfEvent: anEvent.
	node isNil ifTrue: [ ^ false ].
	resume := suspended at: node ifAbsent: [ ^ false ].
	time < resume ifFalse: [
		suspended removeKey: node.
		^ false ].
	events add: anEvent at: resume.
	^ true
]

{ #category : #faults }
TesseraWorld >> nodeOfEvent: anEvent [
	"The voter an event is for — a message's destination, the voter named by a timer or a holder's event, or the voter of the replica an event for a replica names — or nil for the world's own (faults, callers' replies, the authority's traffic, the journal's and the recipient's calls)."
	anEvent first = #net ifTrue: [ ^ anEvent at: 3 ].
	(#(#timer #leaseGrant #leaseDue #validate #releaseEligibility #showStorage #fencesWord) includes: anEvent first) ifTrue: [ ^ anEvent at: 2 ].
	(#(#deliver #arm #apply #answer #serve #probe #wake #checkpoint #led #rangeGrant #fetched #observed #lookedUp #floor #fences #reconciled #dispatched) includes: anEvent first) ifTrue: [ ^ (anEvent at: 2) first ].
	^ nil
]

{ #category : #faults }
TesseraWorld >> endStall: anEvent [
	"{ #validate. node. incarnation }: the stall of the voter's validation ends (#stallValidation), and it validates what is durable (revalidate), for the incarnation that was stalled."
	| node |
	node := nodes at: (anEvent at: 2) ifAbsent: [ ^ self ].
	(incarnations at: (anEvent at: 2)) = (anEvent at: 3) ifFalse: [ ^ self ].
	leases ifNotNil: [ leases advance: (anEvent at: 2) ].
	node deferValidation: false.
	node revalidate.
	leases ifNotNil: [ leases service: (anEvent at: 2) ]
]

{ #category : #inspecting }
TesseraWorld >> historyLinesOfVersion: anInteger [
	"The run as a history in the format's version anInteger: version 1 as the checker read it before TM4's slice 4g, version 2 for one home (TM4), version 3 for every home open in the first group, in the order they opened (TM5's slice 5a4), of its voters and its log (committedLog; TM5's slice 5c), versions 4 and later for every group in which a home is open, by number, each with its voters, its homes in the order they opened and its log (committedLogOfGroup:; TM5's follow-up slice 5j; version 5 slice 5q, which adds the dependency sets; version 9 TM6's slice 6h, which adds the test recipient's mode to the profile). Versions 1 and 2 write the home opened first; before any opened, the world's configuration."
	| homes writer |
	writer := TesseraHistoryWriter new version: anInteger; yourself.
	writer recipient: self recipientMode.
	anInteger >= 4 ifTrue: [
		^ (writer linesFor: history log: log groups: (((1 to: groupNames size) select: [ :each | (self homesOfGroup: each) notEmpty ]) collect: [ :each |
			{ each. perGroup. (self homesOfGroup: each) collect: [ :home | configurations at: home ]. self committedLogOfGroup: each } ]) asArray) asReadOnlyCopy ].
	homes := (self homesOfGroup: 1) isEmpty
		ifTrue: [ { configuration } ]
		ifFalse: [ (self homesOfGroup: 1) collect: [ :each | configurations at: each ] ].
	^ (writer linesFor: history log: log entries: self committedLog configurations: homes voters: perGroup) asReadOnlyCopy
]

{ #category : #ports }
TesseraWorld >> holdsEntryOf: aHome after: anIndex except: someTypes replica: aReplica incarnation: anIncarnation replyTo: aQueue [
	"Whether the replica's voter's log holds an entry of aHome after anIndex, committed or not, of a type that is not one of someTypes (TesseraRaftNode holdsEntryOf:after:except:); answered at once. Yes where a compacted prefix took some of those entries, which the voter's copy has; a voter whose store fails a checksum holds none, and is silent from then on (§2.1)."
	(SharedQueue on: aQueue) nextPut: ((nodes at: aReplica first ifAbsent: [ nil ])
		ifNil: [ false ]
		ifNotNil: [ :node | [ node holdsEntryOf: aHome after: anIndex except: someTypes ] on: TesseraLogFault do: [ :e | e return: (e isKindOf: TesseraLogCompacted) ] ])
]

{ #category : #ports }
TesseraWorld >> blocksOf: aHome after: anIndex replica: aReplica incarnation: anIncarnation replyTo: aQueue [
	"The payloads of aHome's allocation blocks in the replica's voter's log after anIndex, committed or not (TesseraRaftNode blocksOf:after:), read-only; answered at once. #compacted when some of them were dropped with a compacted prefix; a voter whose store fails a checksum answers none, and is silent from then on (§2.1)."
	(SharedQueue on: aQueue) nextPut: ((nodes at: aReplica first ifAbsent: [ nil ])
		ifNil: [ #() ]
		ifNotNil: [ :node |
			[ (node blocksOf: aHome after: anIndex) asReadOnlyCopy ]
				on: TesseraLogFault
				do: [ :e | e return: ((e isKindOf: TesseraLogCompacted) ifTrue: [ #compacted ] ifFalse: [ #() ]) ] ])
]

{ #category : #faults }
TesseraWorld >> checkpoint: aNode home: aHome at: aTime [
	"At aTime, have aNode's replica of aHome, when its voter leads, commit a checkpoint (TesseraHome worldCheckpoint)."
	^ events add: { #checkpoint. self replicaOf: aNode home: aHome } at: aTime
]

{ #category : #ports }
TesseraWorld >> compactThrough: aCut replica: aReplica incarnation: anIncarnation [
	"A replica that applied its home's inclusion record (§1.5, §5.1) has its voter's store drop the log's prefix through the record's cut where the store's verified copy of that home covers it, and only as far as its copy of every home of the group covers (TesseraMemoryStore compactThrough:home:by:; L1015, TM5's slice 5a2); a base that advances is noted in the log ({ time. node. #compacted. base }), and the entries a voter drops are kept in my archive, by group, if none is yet, so that committedLogOfGroup: holds each group's whole log (TM4's slice 4g; TM5's slice 5c; every group from TM5's follow-up slice 5j). Nobody waits, and a replica whose incarnation is gone changes nothing."
	| store before after dropped kept |
	(self isCurrent: aReplica incarnation: anIncarnation) ifFalse: [ ^ self ].
	store := stores at: aReplica first.
	before := store base.
	dropped := [ (store entriesFrom: before + 1) select: [ :each | each index <= aCut ] ] on: TesseraLogFault do: [ :e | e return: #() ].
	after := [ store compactThrough: aCut home: aReplica last by: anIncarnation ] on: TesseraStoreRefused, TesseraLogFault do: [ :e | e return: before ].
	after > before ifFalse: [ ^ self ].
	kept := archive at: (self groupOfVoter: aReplica first) ifAbsentPut: [ Dictionary new ].
	dropped do: [ :each | each index <= after ifTrue: [ kept at: each index ifAbsentPut: [ each ] ] ].
	log add: { time. aReplica first. #compacted. after }
]

{ #category : #ports }
TesseraWorld >> entriesFrom: anIndex replica: aReplica incarnation: anIncarnation replyTo: aQueue [
	"The replica's voter's committed entries from anIndex, every home's, each verified as it is read, read-only; answered at once. #compacted when some of them were dropped with a compacted prefix (TesseraLogCompacted: the replica goes on from its voter's checkpoint). A voter whose store fails a checksum answers none, and is silent from then on (§2.1)."
	(SharedQueue on: aQueue) nextPut: ((nodes at: aReplica first ifAbsent: [ nil ])
		ifNil: [ #() ]
		ifNotNil: [ :node |
			[ (node committedEntriesFrom: anIndex) asReadOnlyCopy ]
				on: TesseraLogFault
				do: [ :e | e return: ((e isKindOf: TesseraLogCompacted) ifTrue: [ #compacted ] ifFalse: [ #() ]) ] ])
]

{ #category : #homes }
TesseraWorld >> firstHome [
	"The home opened first, or nil before one is: the home the selectors that name none mean (invoke:operation:node:at:replyTo:, homeOf:, arm:node:at:, probe:node:at:, checkpoint:at:, #diverge)."
	^ homeOrder isEmpty ifTrue: [ nil ] ifFalse: [ homeOrder first ]
]

{ #category : #inspecting }
TesseraWorld >> homeOf: aNode home: aHome [
	"The actor of aNode's replica of aHome on its current incarnation, or nil: to be asked only while no run is under way."
	^ homes at: (self replicaOf: aNode home: aHome) ifAbsent: [ nil ]
]

{ #category : #inspecting }
TesseraWorld >> homesOpen [
	"The homes open in every group, in the order they opened (homesOfGroup: for one group's)."
	^ homeOrder asArray asReadOnlyCopy
]

{ #category : #callers }
TesseraWorld >> invoke: aRequest operation: aSelector node: aNode home: aHome at: aTime replyTo: aQueue [
	"A caller hands aNode's replica of aHome a delivery at aTime — aSelector #submit: or #lookUp: with an attempt, #query: with a query's bytes —; its response comes back on aQueue unless dropped. Answers the delivery's number. The history notes { time. #invoke. delivery. node. operation. request. home }."
	| id |
	id := self newDelivery: { aQueue. aSelector. aRequest. aNode. aHome }.
	history add: { aTime. #invoke. id. aNode. aSelector. aRequest. aHome }.
	events add: { #deliver. self replicaOf: aNode home: aHome. id } at: aTime.
	^ id
]

{ #category : #ports }
TesseraWorld >> propose: aType home: aHome payload: someBytes term: aTermOrNil replica: aReplica incarnation: anIncarnation replyTo: aQueue [
	"A replica's proposal: its voter appends and replicates it as leader, and the replica yields the baton until the world answers { index. term } or #lost; a voter that does not lead answers #lost at once, the replica keeping the baton; one whose store has no room for the entry's storage class answers #exhausted at once, nothing appended (§2.4; noted in the log { time. node. #exhausted. type }); a replica whose incarnation is gone is answered #crashed. A hold armed for the entry's record fires as it is appended, before any message carries it (fireHoldFor:payload:at:; TM6's slice 6d2b). While a voter that leads has no live lease the proposal waits, nothing appended (TesseraRaftNode isPaused; §6.4.3; TM7's slice 7z), among the others at an index that no commit reaches, until proposePausedOn: proposes it."
	| node actions position |
	node := aReplica first.
	(self isCurrent: aReplica incarnation: anIncarnation) ifFalse: [ ^ (SharedQueue on: aQueue) nextPut: #crashed ].
	leases ifNotNil: [ leases advance: node ].
	actions := OrderedCollection new.
	position := [ [ (nodes at: node) propose: aType home: aHome payload: someBytes term: aTermOrNil into: actions ]
			on: TesseraLogExhausted
			do: [ :e |
				log add: { time. node. #exhausted. aType }.
				e return: #exhausted ] ]
		on: TesseraStoreRefused
		do: [ :e | e return: nil ].
	position = #exhausted ifTrue: [ ^ (SharedQueue on: aQueue) nextPut: #exhausted ].
	position ifNil: [
		(nodes at: node) isPaused ifFalse: [ ^ (SharedQueue on: aQueue) nextPut: #lost ].
		busy := nil.
		paused at: aReplica put: { aType. aHome. someBytes. aTermOrNil }.
		pending at: aReplica put: { SmallInteger maxVal. 0. aQueue }.
		^ self pump ].
	self fireHoldFor: node payload: someBytes at: position first.
	busy := nil.
	pending at: aReplica put: { position first. position last. aQueue }.
	self perform: actions from: node.
	self pump
]

{ #category : #ports }
TesseraWorld >> proposePausedOn: aNode [
	"Propose what the replicas on aNode wanted appended while its voter led without a live lease (propose:home:payload:term:replica:incarnation:replyTo:), once it waits for none any more; what was answered meanwhile, #lost as the voter stepped down, is forgotten."
	(paused isEmpty or: [ (nodes at: aNode) isPaused ]) ifTrue: [ ^ self ].
	(self replicasOf: aNode) do: [ :replica | | wanted proposal |
		wanted := paused removeKey: replica ifAbsent: [ nil ].
		proposal := pending at: replica ifAbsent: [ nil ].
		(wanted notNil and: [ proposal notNil and: [ proposal size = 3 ] ]) ifTrue: [ | actions position |
			actions := OrderedCollection new.
			position := [ (nodes at: aNode) propose: wanted first home: (wanted at: 2) payload: (wanted at: 3) term: wanted last into: actions ]
				on: TesseraLogExhausted, TesseraStoreRefused
				do: [ :e |
					(e isKindOf: TesseraLogExhausted) ifTrue: [ log add: { time. aNode. #exhausted. wanted first } ].
					e return: ((e isKindOf: TesseraLogExhausted) ifTrue: [ #exhausted ] ifFalse: [ nil ]) ].
			(position isNil or: [ position = #exhausted ])
				ifTrue: [ self answerProposalOf: replica with: (position ifNil: [ #lost ]) ]
				ifFalse: [
					self fireHoldFor: aNode payload: (wanted at: 3) at: position first.
					pending at: replica put: { position first. position last. proposal at: 3 }.
					self perform: actions from: aNode ] ] ]
]

{ #category : #ports }
TesseraWorld >> proposeInclusion: someFields replica: aReplica incarnation: anIncarnation [
	"A leader's inclusion record (INC, TesseraHomeEntries inclusionHome:cut:sum:holders:committed:reading:): its voter, as leader, takes its commit index and then its timer's reading as it appends it, since the record carries a tick (§1.5); someFields { home. cut. C. holders }; answers its position { index. term }, or nil where nothing was appended. Nobody waits for its commit; a voter that does not lead appends nothing, nor one whose store has no room left in the reclamation reserve (§2.4; noted { time. node. #exhausted. #checkpointControl }), and the replica asks again when it next asks whether the copies qualify. A hold armed for the INC fires as it is appended (fireHoldFor:payload:at:; §7.3 L2537; TM6's slice 6d2b)."
	| node actions payload bytes position |
	(self isCurrent: aReplica incarnation: anIncarnation) ifFalse: [ ^ nil ].
	node := nodes at: aReplica first.
	node isLeader ifFalse: [ ^ nil ].
	leases ifNotNil: [ leases advance: aReplica first ].
	payload := TesseraHomeEntries inclusionHome: someFields first cut: (someFields at: 2) sum: (someFields at: 3) holders: (someFields at: 4) committed: node commitIndex reading: (self readingOf: aReplica first).
	bytes := TesseraTce encode: payload.
	actions := OrderedCollection new.
	position := [ node propose: #checkpointControl home: someFields first payload: bytes into: actions ]
		on: TesseraStoreRefused, TesseraLogExhausted
		do: [ :e |
			(e isKindOf: TesseraLogExhausted) ifTrue: [ log add: { time. aReplica first. #exhausted. #checkpointControl } ].
			e return: nil ].
	position ifNil: [ ^ nil ].
	self fireHoldFor: aReplica first payload: bytes at: position first.
	self perform: actions from: aReplica first.
	^ position
]

{ #category : #ports }
TesseraWorld >> proposeTick: aHome replica: aReplica incarnation: anIncarnation [
	"A replica's tick (§1.5): its voter, as leader, takes its commit index and then its timer's reading, in that order, and appends the tick (TCK, TesseraHomeEntries) in its term; answers its position { index. term }, or nil where nothing was appended. Nobody waits for its commit, and the replica keeps the baton. A voter that does not lead, or a replica whose incarnation is gone, proposes nothing; a voter whose store has no room left in the readiness reserve appends nothing (§2.4; noted { time. node. #exhausted. #tick }), and the replica's next wake asks again. An appended tick is noted { time. node. #tickProposed. home. index. term. reading }, from which a run tells how long each tick was outstanding (§7.3 'Leaders that do not stay'; TM6's slice 6d2b)."
	| node actions reading payload position |
	(self isCurrent: aReplica incarnation: anIncarnation) ifFalse: [ ^ nil ].
	node := nodes at: aReplica first.
	node isLeader ifFalse: [ ^ nil ].
	leases ifNotNil: [ leases advance: aReplica first ].
	reading := self readingOf: aReplica first.
	payload := TesseraHomeEntries tickHome: aHome committed: node commitIndex reading: reading.
	actions := OrderedCollection new.
	position := [ node propose: #tick home: aHome payload: (TesseraTce encode: payload) into: actions ]
		on: TesseraStoreRefused, TesseraLogExhausted
		do: [ :e |
			(e isKindOf: TesseraLogExhausted) ifTrue: [ log add: { time. aReplica first. #exhausted. #tick } ].
			e return: nil ].
	position ifNil: [ ^ nil ].
	log add: { time. aReplica first. #tickProposed. aHome. position first. position last. reading }.
	self perform: actions from: aReplica first.
	^ position
]

{ #category : #homes }
TesseraWorld >> replicaOf: aNode home: aHome [
	"The key that names aNode's replica of aHome, { node. home } read-only (TM5's slice 5a2): the key of homes, pending and inboxes, what busy holds, and what the events for a replica and a world log port name."
	^ { aNode. aHome } asReadOnlyCopy
]

{ #category : #homes }
TesseraWorld >> replicasOf: aNode [
	"The keys of the voter's replicas that run, in the order their homes opened."
	^ ((homeOrder collect: [ :each | self replicaOf: aNode home: each ]) select: [ :each | homes includesKey: each ]) asArray
]

{ #category : #ports }
TesseraWorld >> reply: aResponse delivery: anId replica: aReplica incarnation: anIncarnation [
	"A replica's response to a delivery, on the network to its caller. A supplier's answer with objects to a fetch is signed on the way by the replica's machine (supplierCredentialOf:home:, the statement of staged objects and facts, edition 18 R9.3 type 14), as a node signs what its replicas supply, the statement naming the replica's group (TM5's slice 5c); the answer of an observation of publication carries that machine's signed credential, whose identity and epoch its requester records (TesseraObservationAnswer withCredential:; §1.2 rule 5, 'Records of answers'; TM5's slice 5e1). A slow supplier's answer that carries more members' bytes than its fault names arrives that many ticks later than the network's delay (slow, the fault #slowSupplier; TM5's slice 5d1)."
	| response delay |
	(self isCurrent: aReplica incarnation: anIncarnation) ifFalse: [ ^ self ].
	response := ((aResponse isKindOf: TesseraBundle) and: [ aResponse hasObjects ])
		ifTrue: [ aResponse signedBy: (self supplierCredentialOf: aReplica first home: aReplica last) group: (self groupOfVoter: aReplica first) suite: TesseraOpenSuite open ]
		ifFalse: [
			(aResponse isKindOf: TesseraObservationAnswer)
				ifTrue: [ aResponse withCredential: (self supplierCredentialOf: aReplica first home: aReplica last) signed ]
				ifFalse: [ aResponse ] ].
	delay := delays first + (random nextBelow: delays last - delays first + 1).
	self schedule: { #reply. anId. response } after: delay + (self slownessOf: aReplica answer: aResponse)
]

{ #category : #homes }
TesseraWorld >> spawnHome: aHome on: aNode [
	"The replica of aHome on a voter's current incarnation, which reaches the voter through its world address."
	homes at: (self replicaOf: aNode home: aHome) put: (TesseraHome spawnWith: (configurations at: aHome) log: (TesseraWorldAddress world: Actor current node: aNode home: aHome incarnation: (incarnations at: aNode))).
	restoration ifNotNil: [ restoration spawned: (self replicaOf: aNode home: aHome) ]
]

{ #category : #ports }
TesseraWorld >> storeCheckpoint: someBytes home: aHome cut: anIndex replica: aReplica incarnation: anIncarnation replyTo: aQueue [
	"A replica's checkpoint of aHome (§5.1): its voter's store keeps it in place of that home's copy before, verified; answered the manifest { home. cut. C }, #refused when the store refuses it (withheld, the quota), #crashed when the replica's incarnation is gone."
	(self isCurrent: aReplica incarnation: anIncarnation) ifFalse: [ ^ (SharedQueue on: aQueue) nextPut: #crashed ].
	(SharedQueue on: aQueue) nextPut: ([ (stores at: aReplica first) putCheckpoint: someBytes home: aHome cut: anIndex by: anIncarnation ]
		on: TesseraStoreRefused, TesseraLogFault
		do: [ :e | e return: #refused ])
]

{ #category : #ports }
TesseraWorld >> startOf: aHome replica: aReplica incarnation: anIncarnation replyTo: aQueue [
	"Where a home created after the voter's log was compacted begins (TesseraMemoryStore startOf:), or nil."
	(SharedQueue on: aQueue) nextPut: ((self isCurrent: aReplica incarnation: anIncarnation) ifTrue: [ (stores at: aReplica first) startOf: aHome ] ifFalse: [ nil ])
]

{ #category : #ports }
TesseraWorld >> storedCheckpointOf: aHome replica: aReplica incarnation: anIncarnation replyTo: aQueue [
	"The content of aHome's checkpoint the replica's voter's store holds, verified as it is read, or nil (recovery, §5.1; a copy per home since TM5's slice 5a1); a copy handed to a replica, which restores it, is noted in the log ({ time. node. #restored. cut })."
	| bytes |
	bytes := (self isCurrent: aReplica incarnation: anIncarnation)
		ifTrue: [ [ (stores at: aReplica first) checkpointBytesOf: aHome ] on: TesseraLogFault do: [ :e | e return: nil ] ]
		ifFalse: [ nil ].
	bytes ifNotNil: [ | manifest |
		manifest := [ (stores at: aReplica first) checkpointManifestOf: aHome ] on: TesseraLogFault do: [ :e | e return: nil ].
		log add: { time. aReplica first. #restored. manifest isNil ifTrue: [ nil ] ifFalse: [ manifest at: 2 ] } ].
	(SharedQueue on: aQueue) nextPut: bytes
]

{ #category : #homes }
TesseraWorld >> wantRange: aRequest replica: aReplica incarnation: anIncarnation [
	"A replica's request for a further range of its home's reservations, { home. kind. number. allocation incarnation } (TesseraHome askForFurtherRanges; TM4's slice 4f5): carried to the identity authority with the leases' traffic (TesseraWorldLeases want:replica:incarnation:), its answer delivered to the replica as worldRangeGranted:. The replica keeps the baton. Nothing for a replica whose incarnation is gone, or in a world without an authority."
	(self isCurrent: aReplica incarnation: anIncarnation) ifFalse: [ ^ self ].
	leases ifNil: [ ^ self ].
	leases want: aRequest replica: aReplica incarnation: anIncarnation
]

{ #category : #inspecting }
TesseraWorld >> directory [
	"{ home. group. placement generation } of every home the deployment's static directory records, in the order recorded (TesseraDirectory entries), read-only."
	^ directory entries
]

{ #category : #callers }
TesseraWorld >> note: aRecord of: aDelivery [
	"Add aRecord of aDelivery to the history, unless the delivery is a stager's fetch (fetch:node:home:at:replyTo:) or a request for observations of publication (observe:home:token:replica:incarnation:): the history records what callers sent and received, and those are between homes, no caller's (§1.2 rule 5, §2.3). A request for observations that is lost on its way closes its channel (closeObservation:; TM5's slice 5e2)."
	| entry |
	entry := deliveries at: aDelivery.
	(entry at: 2) = #fetch: ifTrue: [ ^ aRecord ].
	((entry at: 1) isArray and: [ (entry at: 1) first = #observer ]) ifTrue: [
		(aRecord at: 2) = #undelivered ifTrue: [ self closeObservation: aDelivery ].
		^ aRecord ].
	^ history add: aRecord
]

{ #category : #callers }
TesseraWorld >> fetch: aFetch node: aNode home: aHome at: aTime replyTo: aQueue [
	"A stager's fetch { rootOid. limit. leastRevision } (§1.2 rule 5; TM5's slice 5b2) reaching aNode's replica of aHome at aTime, as a caller's delivery does; the replica answers it at once from its applied state, leader or follower, outside its queue (TesseraHome answerFetch:), its machine signs an answer with objects (reply:delivery:replica:incarnation:), and the TesseraBundle comes back on aQueue after the network's delay. A fetch is no caller's invocation: the history notes none of it (note:of:). Answers the delivery's number."
	| id |
	id := self newDelivery: { aQueue. #fetch:. aFetch. aNode. aHome }.
	events add: { #deliver. self replicaOf: aNode home: aHome. id } at: aTime.
	^ id
]

{ #category : #trust }
TesseraWorld >> supplierCredentialOf: aNode home: aHome [
	"The machine credential of the machine that runs voter aNode (machineOf:), as a replica of each group whose voter it runs — every group I host, roles [1, g] (edition 18 R9.3; TM5's slice 5c) —, under which it signs what its replicas supply and answer: issued as the identity authority issues one out of band at initialization (TesseraAuthority issueCredentialFor:roles:publicKey:), of the deployment, lineage, suite and epoch of the authority's credential the home's configuration carries — of a later epoch once the machine is renewed under leases (TesseraWorldLeases renew:, epochOfMachine:; TM5's slice 5e4b) —, under the open suite TS-0, which signs nothing (TM7 replaces the suite)."
	| issuer machine |
	issuer := TesseraCredential fromSigned: (configurations at: aHome) credential.
	machine := ('node-' , (self machineOf: aNode) printString) utf8Encoded.
	^ TesseraCredential fromSigned: (TesseraOpenSuite open
		signRecord: (TesseraTrustRecords
			machineCredentialSuite: issuer suiteNumber
			deployment: issuer deployment
			lineage: issuer lineage
			epoch: (leases isNil ifTrue: [ issuer epoch ] ifFalse: [ leases epochOfMachine: (self machineOf: aNode) ])
			machine: machine
			roles: ((1 to: groupNames size) collect: [ :each | TesseraTrustRecords replicaOfGroup: each ]) asArray
			publicKey: ('TS-0 ' , machine utf8Decoded) utf8Encoded)
		key: TesseraTrustSuite issuerKeyName)
]

{ #category : #staging }
TesseraWorld >> fetch: aFetch home: aHome token: aToken replica: aReplica incarnation: anIncarnation [
	"A stager's fetch of the replica of aHome on its own machine, a probe's among them (§1.2 rules 5 and 8): fetch:home:token:supplier:replica:incarnation: with the turn 0."
	^ self fetch: aFetch home: aHome token: aToken supplier: 0 replica: aReplica incarnation: anIncarnation
]

{ #category : #staging }
TesseraWorld >> groupOf: aHome replyTo: aQueue [
	"The number of the group the static directory places aHome in (groupNumberOf: of the group it records; TM5's slice 5c), or nil for a home it does not record: what a stager checks a supplier's role and statement against (§1.2 rule 4)."
	| recorded |
	recorded := directory groupOf: aHome.
	(SharedQueue on: aQueue) nextPut: (recorded isNil ifTrue: [ nil ] ifFalse: [ self groupNumberOf: recorded ])
]

{ #category : #groups }
TesseraWorld >> groupNames [
	"The names of the groups I host, by number, read-only."
	^ groupNames asReadOnlyCopy
]

{ #category : #groups }
TesseraWorld >> groupNumberOf: aGroupName [
	"The number of the group named aGroupName — the bytes a home's configuration, the directory and the group's log entries carry (groupNames) —, or nil for a group I do not host."
	1 to: groupNames size do: [ :each | (groupNames at: each) = aGroupName ifTrue: [ ^ each ] ].
	^ nil
]

{ #category : #groups }
TesseraWorld >> groupOfHome: aHome [
	"The number of the group a home open here runs in, which its configuration names, or nil for a home not open here."
	| opened |
	opened := configurations at: aHome ifAbsent: [ ^ nil ].
	^ self groupNumberOf: opened group
]

{ #category : #groups }
TesseraWorld >> groupOfVoter: aNode [
	"The number of the group whose voter aNode is (TM5's slice 5c): group 1's voters are 1 to perGroup, group 2's the next perGroup, and so on."
	^ aNode - 1 // perGroup + 1
]

{ #category : #groups }
TesseraWorld >> homesOfGroup: aGroupNumber [
	"The homes open in group aGroupNumber, in the order they opened."
	^ (homeOrder select: [ :each | (self groupOfHome: each) = aGroupNumber ]) asArray
]

{ #category : #groups }
TesseraWorld >> leadersOfGroup: aGroupNumber [
	"The voters of group aGroupNumber that are up and lead, with their terms, read-only."
	^ (((self votersOfGroup: aGroupNumber) select: [ :each | (self isUp: each) and: [ (nodes at: each) isLeader ] ]) collect: [ :each | { each. (nodes at: each) term } asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #groups }
TesseraWorld >> machineOf: aNode [
	"The machine, 1 to perGroup, that runs voter aNode: every machine runs one voter of each group (T50; TM5's slice 5c)."
	^ aNode - 1 \\ perGroup + 1
]

{ #category : #initialization }
TesseraWorld >> setSeed: aSeed groups: aGroupCount voters: aCount timing: aTiming delays: someDelays [
	"aGroupCount groups of aCount voters each on aCount machines, every machine one voter of each group (T50; TM5's slice 5c), with Raft timing aTiming and network delays someDelays; the first group is named 'group-sim', as every world's one group was before, the further 'group-sim-2' and on."
	time := 0.
	events := TesseraEventQueue new.
	random := TesseraSeededRandom seed: aSeed.
	timing := aTiming.
	delays := someDelays.
	perGroup := aCount.
	groupNames := ((1 to: aGroupCount) collect: [ :each | each = 1 ifTrue: [ 'group-sim' utf8Encoded ] ifFalse: [ ('group-sim-' , each printString) utf8Encoded ] ]) asArray.
	voters := (1 to: aGroupCount * aCount) asArray.
	stores := Dictionary new.
	nodes := Dictionary new.
	incarnations := Dictionary new.
	groups := nil.
	horizon := 0.
	runReply := nil.
	busy := nil.
	log := OrderedCollection new.
	configuration := nil.
	configurations := Dictionary new.
	homeOrder := OrderedCollection new.
	directory := TesseraDirectory new.
	homes := Dictionary new.
	pending := Dictionary new.
	paused := Dictionary new.
	deferred := Dictionary new.
	deliveries := Dictionary new.
	nextDelivery := 0.
	dropped := Set new.
	history := OrderedCollection new.
	inboxes := Dictionary new.
	clocks := Dictionary new.
	seen := 0.
	unincluded := OrderedCollection new.
	lags := OrderedCollection new.
	leases := nil.
	handled := 0.
	suspended := Dictionary new.
	archive := Dictionary new.
	furthest := Dictionary new.
	silent := Set new.
	lost := Set new.
	slow := Dictionary new.
	signsEach := Set new.
	fetches := OrderedCollection new.
	observing := Dictionary new.
	observationLog := OrderedCollection new.
	slowAcks := Dictionary new.
	heldObservations := Set new.
	heldFetches := Dictionary new.
	once := false.
	restoration := nil
]

{ #category : #groups }
TesseraWorld >> voterOf: aMachine group: aGroupNumber [
	"The voter of group aGroupNumber that machine aMachine runs."
	^ aGroupNumber - 1 * perGroup + aMachine
]

{ #category : #groups }
TesseraWorld >> votersOfGroup: aGroupNumber [
	"The voters of group aGroupNumber, ascending."
	^ (aGroupNumber - 1 * perGroup + 1 to: aGroupNumber * perGroup) asArray
]

{ #category : #'instance creation' }
TesseraWorld class >> spawnSeed: aSeed groups: aGroupCount voters: aCount timing: aTiming delays: someDelays [
	"A world of aGroupCount groups of aCount voters each on aCount machines, every machine one voter of each group (T50; TM5's slice 5c), with Raft timing aTiming { electionMin. electionMax. heartbeat. batch } and network delays someDelays { min. max }, in simulated ticks; with one group, the world spawnSeed:voters:timing:delays: spawns."
	^ (Actor spawn: self with: (ActorSpec build: [ :spec |
		spec
			name: 'tessera world';
			arguments: { aSeed. aCount. aTiming asArray asReadOnlyCopy. someDelays asArray asReadOnlyCopy. aGroupCount } asReadOnlyCopy ])) reference
]

{ #category : #staging }
TesseraWorld >> slownessOf: aReplica answer: aResponse [
	"The ticks by which a slow supplier's answer arrives later than the network's delay (the fault #slowSupplier; §1.2 rule 6, 'Bytes and time are two bounds'; TM5's slice 5d1): its fault's ticks for an answer to a fetch that carries more members' bytes than the fault names, 0 for any other answer — one with no members, as an answer to a probe is, comes at once."
	| fault |
	fault := slow at: aReplica ifAbsent: [ ^ 0 ].
	((aResponse isKindOf: TesseraBundle) and: [ aResponse hasObjects ]) ifFalse: [ ^ 0 ].
	^ (aResponse members inject: 0 into: [ :sum :each | sum + each size ]) > fault last
		ifTrue: [ fault first ]
		ifFalse: [ 0 ]
]

{ #category : #inspecting }
TesseraWorld >> fetchLog [
	"The stagers' fetches and their answers, in the order they happened (TM5's slice 5d1), read-only: { time. #fetch. delivery. supplier. root. limit. leastRevision } for a fetch sent to the supplier { node. home }, { time. #lost. nil. supplier. root. limit. leastRevision } for one lost — its supplier nil where the world hosts no group of the home —, and { time. #reply. delivery. members } for an answer arriving at its stager, members the number of objects it carries; a reply's time is its arrival less its fetch's sending, from which a run reports the reply times it used. leastRevision is the revision the fetch names, 0 for none (§1.2 rule 5, 'After an answer shows an OID published'; TM5's slice 5e6, §7.2 L2316)."
	^ (fetches collect: [ :each | each asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #timers }
TesseraWorld >> readingOf: aNode replyTo: aQueue [
	"The node's timer in whole microseconds (readingOf:), answered at once on aQueue: what a replica's world log port reads for its leader's monotonic timer (TesseraWorldLogPort reading; TM5's slice 5d1)."
	(SharedQueue on: aQueue) nextPut: (self readingOf: aNode)
]

{ #category : #staging }
TesseraWorld >> observe: aRequest home: aHome token: aToken replica: aReplica incarnation: anIncarnation [
	"A staging replica's request for observations of publication (§2.3; TM5's slice 5e2), aRequest a TesseraObservationRequest, for aHome's leader: a delivery as a caller's travels (sendObservation:), whose answer reaches the stager as { #observed. replica. incarnation. answer. token } (answerCaller:). Nothing for a replica whose incarnation is gone; a request for a home not open here is lost, and one while aHome's group has no leader waits for the next it elects (sendHeldObservations). The history notes none of it."
	| id |
	(self isCurrent: aReplica incarnation: anIncarnation) ifFalse: [ ^ self ].
	id := self newDelivery: { { #observer. aReplica. anIncarnation. aToken } asReadOnlyCopy. #observePublication:. aRequest. nil. aHome }.
	(self groupOfHome: aHome) ifNil: [ ^ observationLog add: { time. #lost. id. aHome. aRequest oids size } ].
	observing at: id put: nil.
	(self sendObservation: id) ifFalse: [ observationLog add: { time. #held. id. aHome. aRequest oids size } ]
]

{ #category : #staging }
TesseraWorld >> sendObservation: anId [
	"Send the request for observations of the delivery anId to the replica of its home on the home's group's leader — of the highest term, where two voters think they lead —, after a delay the generator draws, and answer true; false, the request still waiting, where the group has no leader that runs a replica of the home, or where a script holds the home's observations back (heldObservations; TM5's slice 5e5b)."
	| entry leaders target |
	entry := deliveries at: anId.
	(heldObservations includes: (entry at: 5)) ifTrue: [ ^ false ].
	leaders := (self leadersOfGroup: (self groupOfHome: (entry at: 5))) asArray sorted: [ :a :b | a last >= b last ].
	leaders isEmpty ifTrue: [ ^ false ].
	target := self replicaOf: leaders first first home: (entry at: 5).
	(homes includesKey: target) ifFalse: [ ^ false ].
	observing at: anId put: target.
	observationLog add: { time. #request. anId. target. (entry at: 3) oids size }.
	self schedule: { #deliver. target. anId } after: (delays first + (random nextBelow: delays last - delays first + 1)).
	^ true
]

{ #category : #staging }
TesseraWorld >> sendHeldObservations [
	"Each request for observations that waits for a leader goes to the leader its home's group has now, if any, in the order the requests were made (sendObservation:)."
	((observing keys select: [ :id | (observing at: id) isNil ]) asArray sorted: [ :a :b | a <= b ]) do: [ :id | self sendObservation: id ]
]

{ #category : #staging }
TesseraWorld >> closeObservation: anId [
	"The channel of the request for observations of the delivery anId closed — the voter of the replica it went to crashed, or the delivery was lost —: the stager hears #closed in place of an answer, and sends the request again (TesseraHome observed:token:; §2.3, 'One request at a time')."
	| caller |
	(observing includesKey: anId) ifFalse: [ ^ self ].
	observing removeKey: anId.
	caller := (deliveries at: anId) at: 1.
	observationLog add: { time. #closed. anId }.
	self schedule: { #observed. caller at: 2. caller at: 3. #closed. caller at: 4 } after: 0
]

{ #category : #inspecting }
TesseraWorld >> observationLog [
	"The requests for observations of publication and what became of them, in the order it happened (TM5's slice 5e2), read-only: { time. #request. delivery. replica. oids }, { time. #held. delivery. home. oids }, { time. #lost. delivery. home. oids }, { time. #answer. delivery } and { time. #closed. delivery }."
	^ (observationLog collect: [ :each | each asReadOnlyCopy ]) asArray asReadOnlyCopy
]

{ #category : #staging }
TesseraWorld >> fetch: aFetch home: aHome token: aToken supplier: aTurn replica: aReplica incarnation: anIncarnation [
	"A stager's fetch (§1.2 rule 5; TM5's slice 5b3): aReplica's staging asks aFetch { rootOid. limit. leastRevision } of a replica of aHome — the voter of aHome's group on the machine aTurn places after the stager's own, its own machine for aTurn 0, the machines taken in turn and from the first again past the last (TM5's slice 5e2b: the turn counts the suppliers that declined the fetch for lagging its least revision, so that the stager 'then fetches it from another supplier of the home') —, a delivery on the network as a caller's is; the supplier answers it from its applied state outside its queue (TesseraHome answerFetch:), its machine signs an answer with objects on the way back (reply:delivery:replica:incarnation:), and the answer reaches the stager as worldFetched:token: (answerCaller:, #fetched). Nothing for a replica whose incarnation is gone; a fetch for a home not open here, or whose replica on that machine is down or a script silenced (silent, the fault #silenceSupplier), is lost, as one to a supplier that does not answer. A fetch to a replica whose machine signs one member to a reply (signsEach, the fault #signEach; TM5's slice 5d1) carries #eachSigned as its fourth element. A fetch of a root a script holds back (heldFetches, the fault #holdFetchesOf; TM5's slice 5e5c) is noted as sent and waits, { supplier. delivery }, until the fault #releaseFetchesOf sends it. The fetch log notes each fetch sent, { time. #fetch. delivery. supplier. root. limit. leastRevision }, and each lost, { time. #lost. nil. supplier. root. limit. leastRevision } (fetchLog; the least revision since TM5's slice 5e6, §7.2 L2316); the history notes none of it (note:of:)."
	| number machine supplier id |
	(self isCurrent: aReplica incarnation: anIncarnation) ifFalse: [ ^ self ].
	number := self groupOfHome: aHome.
	number ifNil: [ ^ fetches add: { time. #lost. nil. nil. aFetch first. aFetch at: 2. aFetch at: 3 } ].
	machine := (self machineOf: aReplica first) - 1 + aTurn \\ perGroup + 1.
	supplier := self replicaOf: (self voterOf: machine group: number) home: aHome.
	((homes includesKey: supplier) and: [ (silent includes: supplier) not ]) ifFalse: [ ^ fetches add: { time. #lost. nil. supplier. aFetch first. aFetch at: 2. aFetch at: 3 } ].
	id := self newDelivery: { { #stager. aReplica. anIncarnation. aToken } asReadOnlyCopy. #fetch:. (signsEach includes: supplier) ifTrue: [ (aFetch , #(#eachSigned)) asReadOnlyCopy ] ifFalse: [ aFetch ]. supplier first. aHome }.
	fetches add: { time. #fetch. id. supplier. aFetch first. aFetch at: 2. aFetch at: 3 }.
	(heldFetches includesKey: aFetch first) ifTrue: [ ^ (heldFetches at: aFetch first) add: { supplier. id } asReadOnlyCopy ].
	self schedule: { #deliver. supplier. id } after: (delays first + (random nextBelow: delays last - delays first + 1))
]

{ #category : #homes }
TesseraWorld >> lookUp: someOids token: aToken replica: aReplica incarnation: anIncarnation [
	"A staging replica's lookup at the identity authority (TesseraHome requestLookups; §1.2 rule 5, 'An OID that no home holds'; TM5's slice 5e4a): carried to the authority with the leases' traffic (TesseraWorldLeases lookUp:token:replica:incarnation:), its answer delivered to the replica as worldLookedUp:token:. A world with no authority loses it, and the attempt waits at its position, as it does while the authority cannot be reached."
	(self isCurrent: aReplica incarnation: anIncarnation) ifFalse: [ ^ self ].
	leases ifNil: [ ^ log add: { time. #lookupLost. aReplica first. someOids size } ].
	leases lookUp: someOids token: aToken replica: aReplica incarnation: anIncarnation
]

{ #category : #inspecting }
TesseraWorld >> lookupLog [
	"The lookups at the identity authority and what became of them as they reached it, in order (TesseraWorldLeases lookupLog; TM5's slice 5e4a): { time. #lookupAnswered or #lookupHeld. node. number of OIDs }; empty without an authority."
	leases isNil ifTrue: [ ^ #() ].
	^ leases lookupLog
]

{ #category : #trust }
TesseraWorld >> raiseFloor: someFloorBytes [
	"Hand the issuer's floor statement someFloorBytes to every replica of every home on a voter that is up, each as an event of its own now, { #floor. replica. incarnation. bytes } (TesseraHome worldRaiseFloor:; §6.5.3; TM5's slice 5e4b). A voter that is down, or boots later, keeps its configuration's floor."
	homes keysDo: [ :replica |
		(self isUp: replica first) ifTrue: [
			events add: { #floor. replica. incarnations at: replica first. someFloorBytes } asReadOnlyCopy at: time ] ]
]

{ #category : #homes }
TesseraWorld >> wakeWaiting: aReplica token: aToken [
	"A wake of the ledger's schedule, { epoch. offset }, for a replica whose turn waits for its proposal: handed to the waiting turn on the proposal's reply cell, with the baton, since a tick may be proposed while an entry of the home is unresolved (§1.2, §1.5; TesseraWorldLogPort propose:home:payload:term:whileWaiting:; TM5's slice 5e5a). The baton comes back by yieldWaitingFrom:incarnation:, the proposal still waiting. Whether it went: no other wake goes so, nor one to a proposal already answered, whose answer is due."
	| proposal |
	(aToken first isKindOf: Symbol) ifTrue: [ ^ false ].
	proposal := pending at: aReplica.
	proposal size > 3 ifTrue: [ ^ false ].
	busy := aReplica.
	(SharedQueue on: (proposal at: 3)) nextPut: { #wake. aToken } asReadOnlyCopy.
	^ true
]

{ #category : #ports }
TesseraWorld >> yieldWaitingFrom: aReplica incarnation: anIncarnation [
	"A replica whose proposal waits has taken a wake of the ledger's schedule (wakeWaiting:token:): the baton is free again, its proposal still waiting, and the run goes on."
	(busy = aReplica and: [ self isCurrent: aReplica incarnation: anIncarnation ]) ifTrue: [ busy := nil ].
	self pump
]

{ #category : #ports }
TesseraWorld >> proposeTick: aHome replica: aReplica incarnation: anIncarnation replyTo: aQueue [
	"proposeTick:replica:incarnation:, its position, read-only so that it crosses to the replica, or nil answered at once on aQueue: the replica counts the entries of its home appended ahead of the slot, so that the entry it proposes next names the revision it will be applied at (TesseraHome nextRevision; TM5's slice 5e5a)."
	| position |
	position := self proposeTick: aHome replica: aReplica incarnation: anIncarnation.
	(SharedQueue on: aQueue) nextPut: (position ifNotNil: [ :found | found asReadOnlyCopy ])
]

{ #category : #ports }
TesseraWorld >> proposeInclusion: someFields replica: aReplica incarnation: anIncarnation replyTo: aQueue [
	"proposeInclusion:replica:incarnation:, its position, read-only, or nil answered at once on aQueue, as a tick's is (proposeTick:replica:incarnation:replyTo:; TM5's slice 5e5a)."
	| position |
	position := self proposeInclusion: someFields replica: aReplica incarnation: anIncarnation.
	(SharedQueue on: aQueue) nextPut: (position ifNotNil: [ :found | found asReadOnlyCopy ])
]

{ #category : #homes }
TesseraWorld >> putOff: anEvent for: aReplica [
	"Keep an event for a replica whose turn waits for its proposal, after those kept before it, until the proposal is answered or the replica's voter crashes (releasePutOff:). Before, such an event was scheduled again a tick later, and again, so that every tick a slow commit waited cost the run an event for each one put off (TM5's slice 5e5a)."
	(deferred at: aReplica ifAbsentPut: [ OrderedCollection new ]) add: anEvent
]

{ #category : #homes }
TesseraWorld >> releasePutOff: aReplica [
	"The replica's proposal is answered, or its voter crashed: the events put off for it (putOff:for:) are scheduled a tick from now in the order they came, the tick at which trying each again every tick first found the proposal gone; each is looked at then as when it first came — put off again if the replica waits for a further proposal, dropped if its incarnation or its home is gone."
	(deferred removeKey: aReplica ifAbsent: [ ^ self ]) do: [ :each | self schedule: each after: 1 ]
]

{ #category : #inspecting }
TesseraWorld >> waitsForProposal: aReplica [
	"Whether aReplica, { node. home }, has a turn that waits for its proposal (pending): its actor is in that turn, so that a question sent to it meanwhile waits behind the turn until the proposal is answered, which only a run of mine does — a test that asks a replica between runs asks only when this is false (TM5's slice 5e6)."
	^ pending includesKey: aReplica
]

{ #category : #inspecting }
TesseraWorld >> committedLogOfGroup: aGroupNumber [
	"Group aGroupNumber's committed entries from the first, read-only, so that they cross to the asker: those of its voter that is up, has not stopped and has committed most — of those, the one whose log was compacted least —, verified as they are read, from the entry after its log's base, and before them the entries a compaction dropped, kept in my archive by group (TM4's slice 4g; a compacted prefix is in a checkpoint, not in a log; every group from TM5's follow-up slice 5j). A voter that started again and hears no leader does not know any more what it knew to be committed: the entries between are those of any voter's store that holds the last one of them (furthest; TM9)."
	| best base entries kept archived |
	best := ((self votersOfGroup: aGroupNumber) select: [ :each | (self isUp: each) and: [ (nodes at: each) isStopped not ] ]) inject: nil into: [ :found :each |
		(found isNil
			or: [ (nodes at: each) commitIndex > (nodes at: found) commitIndex
			or: [ (nodes at: each) commitIndex = (nodes at: found) commitIndex and: [ (nodes at: each) store base < (nodes at: found) store base ] ] ])
				ifTrue: [ each ] ifFalse: [ found ] ].
	best ifNil: [ ^ #() ].
	base := (nodes at: best) store base.
	entries := [ (nodes at: best) committedEntriesFrom: base + 1 ] on: TesseraLogFault do: [ :e | e return: #() ].
	archived := archive at: aGroupNumber ifAbsent: [ Dictionary new ].
	kept := ((1 to: base) collect: [ :index | archived at: index ifAbsent: [ nil ] ]) asArray reject: [ :each | each isNil ].
	^ (kept , entries asArray , (self committedEntriesOfGroup: aGroupNumber after: base + entries size)) asReadOnlyCopy
]

{ #category : #inspecting }
TesseraWorld >> committedEntriesOfGroup: aGroupNumber after: anIndex [
	"The entries after anIndex through the last one that a voter of the group ever knew to be committed (noteCommitted:by:), from a store that holds that one."
	| last |
	last := furthest at: aGroupNumber ifAbsent: [ ^ #() asArray ].
	last first <= anIndex ifTrue: [ ^ #() asArray ].
	(self votersOfGroup: aGroupNumber) do: [ :each | | store found |
		store := stores at: each.
		found := [ (store base <= anIndex and: [ store lastIndex >= last first and: [ (store termAt: last first) = last last ] ])
			ifTrue: [ ((anIndex + 1 to: last first) collect: [ :i | store entryAt: i ]) asArray ]
			ifFalse: [ nil ] ] on: TesseraLogFault do: [ :e | e return: nil ].
		found notNil ifTrue: [ ^ found ] ].
	^ #() asArray
]

{ #category : #events }
TesseraWorld >> noteCommitted: anIndex by: aNode [
	"The voter knows its log to be committed through anIndex: kept where no voter of its group knew as much before, as { index. term }."
	| group |
	group := self groupOfVoter: aNode.
	(furthest at: group ifAbsent: [ #(0) ]) first < anIndex ifTrue: [ furthest at: group put: { anIndex. (stores at: aNode) termAt: anIndex } ]
]

{ #category : #staging }
TesseraWorld >> rangeOf: anOid replyTo: aQueue [
	"The record { home. low. high } of the first reservation the static directory records that holds anOid, or nil (TesseraDirectory rangeOf:): the records of range reservations a leader routes a declared OID by, as the deployment distributes them in Phase 0 (§1.1.2; §1.2 rule 5, L453; TESSERA v1.6, slice 5m)."
	(SharedQueue on: aQueue) nextPut: (directory rangeOf: anOid)
]

{ #category : #leases }
TesseraWorld >> noteReservation: aRecord [
	"Note in my log, at the present time, that the identity authority reserved a home a further range: aRecord is { home. kind. number. low. high }, kind #oids or #effectIds and number 2 or more (a home's first range is its configuration's). The history writes it as a reservation event (the format's version 6), so that the checker resolves an OID to the home a range was reserved to whether or not that home's log holds the range (§1.1.2; §1.2 rule 5, L453; §7.2 L2293). A range already noted, which the authority answers again for a lost answer or a second leader, is noted once."
	| noted |
	noted := log detect: [ :each | (each at: 2) = #reservation and: [ (each copyFrom: 3 to: 5) = (aRecord copyFrom: 1 to: 3) ] ] ifNone: [ nil ].
	noted ifNotNil: [ ^ self ].
	log add: ({ time. #reservation } , aRecord) asReadOnlyCopy
]

{ #category : #leases }
TesseraWorld >> wantCertification: aRequest replica: aReplica incarnation: anIncarnation [
	"A replica's request for the runs of sessions closed at the identity authority, { home. low. limit. token } (TesseraHome askForCertificationIn:; TM6's slices 6c and 6n): noted as { time. node. #certificationAsked. home. term }, the voter's term, so that a run can see each new leader ask once its term begins (§7.3 L2525), and carried to the authority with the leases' traffic (TesseraWorldLeases wantCertification:replica:incarnation:), as a request for a range is (wantRange:replica:incarnation:); dropped from a replica that is not current, or in a world without an authority."
	(self isCurrent: aReplica incarnation: anIncarnation) ifFalse: [ ^ self ].
	leases ifNil: [ ^ self ].
	log add: { time. aReplica first. #certificationAsked. aRequest first. (nodes at: aReplica first) term }.
	leases wantCertification: aRequest replica: aReplica incarnation: anIncarnation
]

{ #category : #dispatch }
TesseraWorld >> useDispatch: aMode seed: aSeed [
	"Give the deployment a test journal and a test recipient of aMode (#idempotent, #nonIdempotent or #seenBeforeCreate), which my TesseraWorldDispatch keeps as my own objects, across every crash and restart of the homes (§6.4.5; TM6's slice 6h); its delays drawn from a generator of its own, so that a run without it draws what it did before. A home dispatches only where its configuration's dispatchMode is #nonProduction."
	dispatch := TesseraWorldDispatch world: self recipient: aMode seed: aSeed delays: delays.
	^ true
]

{ #category : #dispatch }
TesseraWorld >> wantDispatch: aRequest replica: aReplica incarnation: anIncarnation [
	"A leader's request to the test journal or the test recipient, { home. target. operation. arguments. token. attempt } (TesseraHome ask:of:with:ids:attempt:; TM6's slice 6h): carried by my dispatch component, its answer delivered to the replica as worldDispatched:; dropped where the incarnation is gone or I have no journal, as in Phase 0a."
	(self isCurrent: aReplica incarnation: anIncarnation) ifFalse: [ ^ self ].
	dispatch ifNil: [ ^ self ].
	dispatch want: aRequest replica: aReplica incarnation: anIncarnation
]

{ #category : #dispatch }
TesseraWorld >> dispatchReport [
	"{ recipient mode. requests performed. orders the recipient made }, or nil without a journal (TM6's slice 6h)."
	^ dispatch ifNotNil: [ :each | each report ]
]

{ #category : #dispatch }
TesseraWorld >> journalRecordOf: anEffectId [
	"The test journal's record of an effect, { state. attempts. resolution } or { #unknown } (TM6's slice 6h)."
	^ dispatch journalRecordOf: anEffectId
]

{ #category : #dispatch }
TesseraWorld >> ordersOf: anEffectId [
	"Every order the test recipient made under an effect ID, { effectId. instruction. order } each (TM6's slice 6h)."
	^ dispatch ordersOf: anEffectId
]

{ #category : #timers }
TesseraWorld >> bootBaseOf: aNode [
	"The reading, in microseconds, at which the node's timer starts when it boots: 0 unless timerBase:node: set another. A clock is { origin. reading. rate } and, once a base was set or the node booted, { origin. reading. rate. bootBase }."
	| clock |
	clock := clocks at: aNode ifAbsent: [ ^ 0 ].
	^ clock size >= 4 ifTrue: [ clock at: 4 ] ifFalse: [ 0 ]
]

{ #category : #network }
TesseraWorld >> sendEntriesOnce [
	"From their next boot on my voters send each entry once, as a node's voter does over its channels (TesseraRaftNode isToldOfLosses:; TM7's slice 7p). My network is worse than such a channel: it loses messages, lets a later one overtake an earlier one, and tells nobody."
	once := true.
	^ #set
]

{ #category : #timers }
TesseraWorld >> timerBase: aReading node: aNode [
	"The node's timer reads aReading microseconds when it boots, at whatever rate it is set to (§7.3 'Leaders that do not stay': each new leader's timer far above or far below the last one's; TM6's slice 6d2b). Only for a node that is not up, so that no running timer jumps: a lease holder measures its lease on its voter's timer (TesseraWorldLeases advance:). Answers #set, or #refused for a node that is up."
	(self isUp: aNode) ifTrue: [ ^ #refused ].
	clocks at: aNode put: { time. aReading. (clocks at: aNode ifAbsent: [ #(0 0 1) ]) at: 3. aReading }.
	^ #set
]

{ #category : #ports }
TesseraWorld >> wake: aReplica incarnation: anIncarnation afterReading: someMicros token: aToken [
	"A replica asks to be woken once its voter's timer has run someMicros microseconds from its reading now, with aToken (worldWake:), as a real home's wake runs on the oscillator its timer reads: on a timer that runs fast or slow (setRate:of:) the wait in simulated ticks is shorter or longer, so that a leader's ticks fall at their offsets on its own timer (§1.5; found by §7.3 'Leaders that do not stay', TM6's slice 6d2b, where a leader fast by the rate bound ticked a hundredth late by its own timer). At rate 1 it is wake:incarnation:after:token: with the microseconds rounded up to whole ticks. A wake for an incarnation that is gone by then is dropped. With the token { #room }, a home's request for room in its voter's store (TesseraHome askForRoom; §2.4; TM6's slice 6i2), the wake goes to every home of the voter whose checkpoint would give some (TesseraStorageAccount homesBehindAt:after:)."
	| node delay behind |
	(self isCurrent: aReplica incarnation: anIncarnation) ifFalse: [ ^ self ].
	node := aReplica first.
	delay := (self tickOf: (self readingOf: node) + someMicros node: node) - time.
	aToken first = #room ifFalse: [ ^ self schedule: { #wake. aReplica. anIncarnation. aToken } after: delay ].
	behind := [ (nodes at: node) storageAccount homesBehindAt: time after: delay ] on: TesseraLogFault do: [ :e | e return: #() ].
	behind do: [ :each | self schedule: { #wake. self replicaOf: node home: each. anIncarnation. aToken } after: delay ]
]

{ #category : #faults }
TesseraWorld >> fireHoldFor: aNode payload: someBytes at: anIndex [
	"The voter aNode, leading the first group, has appended at anIndex an entry whose record someBytes encodes; a hold armed for the record's code ({ #holdOnProposal. code. kind. ticks }; §7.3 L2532 to L2537, 'A delayed anchor'; TM6's slices 6d2b and 6n) fires now, before any message carries the entry: every other voter of the group has its validation stalled for ticks (#validation, a late commit: no majority holds the entry eligible until then), or its acknowledgments slowed by ticks for that long (#acks, late knowledge: a majority holds the entry eligible at once and the leader learns of it ticks later), or its eligibility held from the entry's index on for ticks (#eligibility, the late commit across a change of leader of L2537: the entry durable on each and eligible on none, while each votes, campaigns and may lead, so that no majority holds it, or any entry after it, eligible in its own term or the next until then; TesseraRaftNode holdEligibilityFrom:). Once each, noted { time. #fault. #holdOnProposal. code. index. kind }."
	| code hold others |
	(holds isNil or: [ holds isEmpty ]) ifTrue: [ ^ self ].
	(self groupOfVoter: aNode) = 1 ifFalse: [ ^ self ].
	code := [ (TesseraTce decode: someBytes) first ] on: Error do: [ :e | e return: nil ].
	hold := holds removeKey: code ifAbsent: [ ^ self ].
	log add: { time. #fault. #holdOnProposal. code. anIndex. hold first }.
	others := (self votersOfGroup: 1) reject: [ :each | each = aNode ].
	others do: [ :each |
		hold first = #validation ifTrue: [
			(nodes at: each ifAbsent: [ nil ]) ifNotNil: [ :voter |
				voter deferValidation: true.
				self schedule: { #validate. each. incarnations at: each } after: hold last ] ].
		hold first = #eligibility ifTrue: [
			(nodes at: each ifAbsent: [ nil ]) ifNotNil: [ :voter |
				voter holdEligibilityFrom: anIndex.
				self schedule: { #releaseEligibility. each. incarnations at: each } after: hold last ] ].
		hold first = #acks ifTrue: [
			slowAcks at: each put: hold last.
			self fault: { #slowAcks. each. 0 } asReadOnlyCopy at: time + hold last ] ]
]

{ #category : #ports }
TesseraWorld >> reserveOutbox: someBytes quota: aQuota replica: aReplica incarnation: anIncarnation replyTo: aQueue [
	"The replica's voter, as leader, reserves the charge of its home's effectful transition within the group's outbox quota (TesseraRaftNode reserveOutbox:home:quota:; §2.4 L1033; TM6's slice 6i); #notLeader for a replica whose incarnation is gone. Answered at once."
	(SharedQueue on: aQueue) nextPut: ((self isCurrent: aReplica incarnation: anIncarnation)
		ifTrue: [ (nodes at: aReplica first) reserveOutbox: someBytes home: (aReplica at: 2) quota: aQuota ]
		ifFalse: [ #notLeader ])
]

{ #category : #ports }
TesseraWorld >> reportOutbox: someBytes replica: aReplica incarnation: anIncarnation replyTo: aQueue [
	"The replica's home has applied outbox items of someBytes in all, which its voter's account takes (TesseraRaftNode reportOutbox:home:); nothing for a replica whose incarnation is gone. Answered at once."
	(self isCurrent: aReplica incarnation: anIncarnation) ifTrue: [ (nodes at: aReplica first) reportOutbox: someBytes home: (aReplica at: 2) ].
	(SharedQueue on: aQueue) nextPut: true
]

{ #category : #ports }
TesseraWorld >> releaseOutboxOf: aReplica incarnation: anIncarnation replyTo: aQueue [
	"The replica's home's reserved transition is resolved, and its voter's account drops the reservation (TesseraRaftNode releaseOutbox:); nothing for a replica whose incarnation is gone. Answered at once."
	(self isCurrent: aReplica incarnation: anIncarnation) ifTrue: [ (nodes at: aReplica first) releaseOutbox: (aReplica at: 2) ].
	(SharedQueue on: aQueue) nextPut: true
]

{ #category : #inspecting }
TesseraWorld >> outboxAccountOf: aNode [
	"aNode's group outbox account, { total. { home. backlog. reserved } of each home } (TesseraOutboxAccount report; TM6's slice 6i): what a run reports."
	^ (nodes at: aNode) outboxAccount report
]

{ #category : #inspecting }
TesseraWorld >> registrationOf: anEffectId [
	"The bytes of the association the test journal registered for the key that names anEffectId, or nil (TM6's slice 6j)."
	^ dispatch registrationOf: anEffectId
]

{ #category : #faults }
TesseraWorld >> endEligibilityHold: anEvent [
	"{ #releaseEligibility. node. incarnation }: the hold of the voter's eligibility from an entry on ends (the hold #eligibility, fireHoldFor:payload:at:; §7.3 L2537; TM6's slice 6n), and it validates what is durable (revalidate), for the incarnation that was held."
	| node |
	node := nodes at: (anEvent at: 2) ifAbsent: [ ^ self ].
	(incarnations at: (anEvent at: 2)) = (anEvent at: 3) ifFalse: [ ^ self ].
	leases ifNotNil: [ leases advance: (anEvent at: 2) ].
	node holdEligibilityFrom: nil.
	node revalidate.
	leases ifNotNil: [ leases service: (anEvent at: 2) ]
]

{ #category : #ports }
TesseraWorld >> noteWaitingEnded: aHome replica: aReplica incarnation: anIncarnation replyTo: aQueue [
	"A replica's leader found nothing at its home waiting on elapsed time any more at a wake of its ledger's schedule, and stopped ticking (§1.5; TesseraHome endWaiting; TM6's slice 6n): noted as { time. node. #waitingEnded. home. term. reading } where its voter leads, so that a run measures a waiting tail only where something waited throughout to the term's end (§1.5 'What a term credits'; TesseraChurnCase tailOf:at:in:committed:); answered at once."
	| node |
	node := nodes at: aReplica first ifAbsent: [ nil ].
	((self isCurrent: aReplica incarnation: anIncarnation) and: [ node notNil and: [ node isLeader ] ]) ifTrue: [
		log add: { time. aReplica first. #waitingEnded. aHome. node term. self readingOf: aReplica first } ].
	(SharedQueue on: aQueue) nextPut: #noted
]

{ #category : #dispatch }
TesseraWorld >> anyPendingEvent: aBlock [
	"Whether an event due later, or one put off for a replica whose turn waits for its proposal (deferred), satisfies aBlock: the test as the operator looks for an attempt still on its way before it authorizes a further one (TesseraWorldDispatch findingAgainstAnotherAttemptOf:; §6.4.2 L1649; TM6's slice 6n)."
	(events anySatisfy: aBlock) ifTrue: [ ^ true ].
	^ deferred values anySatisfy: [ :each | each anySatisfy: aBlock ]
]

{ #category : #dispatch }
TesseraWorld >> proposesDispatchingOf: anEffectId [
	"Whether a replica's turn waits for the commit of an outbox entry that records Dispatching for anEffectId (OBC [93, home, changes], a change of code 2): its leader holds the journal's authorization and sends the attempt once the entry commits (TesseraHome journalAuthorized:reply:), an attempt held unsent (§6.4.2 L1649; TM6's slice 6n); one that waits for its voter's lease with the others."
	pending keysAndValuesDo: [ :replica :proposal | | wanted |
		wanted := paused at: replica ifAbsent: [
			[ | entry |
				entry := (nodes at: replica first) store entryAt: proposal first.
				{ entry type. nil. entry payload } ] on: Error do: [ :e | e return: nil ] ].
		(wanted notNil and: [ wanted first = #outboxControl ]) ifTrue: [ | record |
			record := [ TesseraTce decode: (wanted at: 3) ] on: Error do: [ :e | e return: #(0) ].
			(record first = 93 and: [ (record at: 3) anySatisfy: [ :change | change first = anEffectId and: [ (change at: 2) = 2 ] ] ]) ifTrue: [ ^ true ] ] ].
	^ false
]

{ #category : #inspecting }
TesseraWorld >> homeStorageAt: aNode [
	"{ home. log. copy. holdings } of each home that takes something of aNode's store, in ascending order of home, as its voter counts them (TesseraStorageAccount report; §2.4; TM6's slice 6i2): each home's use of its quota, which a run reports."
	^ (nodes at: aNode) storageAccount report
]
