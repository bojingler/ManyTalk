"I am what a home's replica is started with (TESSERA §1.1.2, §6.4.1): its home ID and timeline, the identity of its group's log, the name of its root object's class and the names of the classes its objects may have (a class is no value, so it is named, ADR-T01 B), the reservation of serials the identity authority made for it and the reservation of its effect IDs (§6.4.1: ""Effect IDs come from durable non-reusing reservations""; none when not given, so that effect-producing work is not admitted, AllocationExhausted), the code manifest identity its receipts name (§1.1.6), and the identity authority's credential and floor, as signed bytes, under which it verifies a statement of a session's issuance (§1.4, §6.5.5). A leader allocates from blocks it takes from the reservations (§1.1.1, 'Allocation by term'): blockSerials and blockEffects are a block's size, reserveSerials and reserveEffects what the blocks it holds must still supply before it admits a turn — the most one turn may take —; P0-default-24's values (2^14 and 2^8 a block, 10,000 OIDs and 16 effect IDs a turn) unless a gate run shrinks them (withBlocksOf:effects:reserving:and:). queuePositions and groupBound size the leader's attempt queue and each of its waiting groups (§6.2; 1,024 and 64), which a gate run may scale and must report (Appendix A, Service envelope; withQueueOf:groupsOf:). tickInterval (microseconds) and rateBound (a Fraction) are the ledger of elapsed time's (§1.5): the profile's 60 seconds, which a gate run scales with T_retire and must report, and its timer's rate bound 1.01 (Appendix A, Elapsed-time evidence; withTicksOf:rateBound:). retireAfter is T_retire and inclusionLag the inclusion lag bound, both in microseconds (§1.5; Appendix A: 24 hours and 1 hour), which a gate run may scale — T_retire to no less than 60 seconds — and must report (withRetirementAfter:inclusionLag:). dispositionPeriod (microseconds) and dispositionBound (units of 8 bytes) are those of the records of compacted sessions' dispositions (§1.5; Appendix A: 30 days and 65,536 units), which a gate run may scale — the period to no less than 60 seconds — and must report (withDispositionsFor:bound:). outboxQuota is the bytes of outbox items the home may hold until they are compacted — pending, registered, dispatching, resolved or unresolved alike (§2.4 L1031) —, each item charged at its full self-contained size at admission (§2.4, 'Outbox backlog isolation'; Appendix A: 32 MiB per home), and groupOutboxQuota the bytes the homes of its group may hold together (Appendix A: 256 MiB per group; every home of a group is given the same), which its voter, as leader, keeps the account of across the homes and reserves each effectful transition's charge from before it is proposed (TesseraOutboxAccount; TM6's slice 6i); a run may scale both and must report them and their ratio (§2.4 L1107; TesseraProfile outboxQuotaRatio; withOutboxQuota:, withOutboxQuota:group:). maxBatch is the number of requests one entry may carry (Appendix A, Batching: 1 for the conformance run), carried as a parameter for the model and the harness (§7.1); home batches (§1.2) are optional in Phase 0 and not built, so a configuration with another value is refused (withMaxBatch:). stagedBytes, stagingPlaces and stagingDeadline are the leader's staging of declared dependencies (§1.2 rules 6 and 8; TM5's slice 5b3): the staged-byte bound on what one binding declares, the number of staging places and the staging deadline in microseconds — Appendix A: 1 MiB, 4 places and 10 seconds; the gate staging scale is 256 KiB with four places —, which a gate run may scale and must report (withStagedBytes:places:deadline:). observationOids is k, the OIDs one request for observations of publication or one lookup names at most (§2.3, 'What a request names'; TesseraProfile observationOids, 478), which a gate run may scale, so that more attempts await a home than one request names with a queue of a few dozen positions, and must report (withObservationOids:; TM5's slice 5e5b); a scaled k below the OIDs that a binding of the run declares breaks §2.3's 'The OIDs that an attempt declares always fit', so such a run declares no more. cacheBytes is the room of the leader's optional cache of verified objects and facts, counted as staging counts them (§1.2 rule 8, 'An optional cache'; TesseraStagingCache; TM5's slice 5f): 0, no cache, unless a run gives it room — Appendix A allows 12 MiB of the staging memory beside the places (TesseraProfile stagingCacheBytes) —, which it must report (withCacheBytes:); nothing is promised of a cache, and no outcome may differ with it. dependencySet is the most objects a turn's dependency set may hold, past which the turn is refused NotAdmitted(LimitExceeded(dependencySet)) and records nothing (§1.3 L582; Appendix A L3332: 10,000; TesseraProfile dependencySet; TESSERA v1.6, slice 5q), which a run may scale and must report (withDependencySet:), so that a case at the bound need not publish 10,000 objects in one turn: in the image that takes some 8 seconds, past a test's step budget under manytalk test. certificationEvery (microseconds) and certificationCount are the leader's requests to the identity authority for the certification of closed runs of sessions (§1.5 L882; Appendix A L3362: at least every 6 hours, and at once when more than 1,024 sessions have been closed at the home, outside certified coverage, since the last request), which a gate run may scale — the interval with T_retire — and must report (withCertificationEvery:count:; TM6's slice 6c). openSessions is the most sessions the home may hold recorded and open there, at which a first use of a session — an attempt under a session the home has not recorded, other than a request to close it — is refused at step 3 NotAdmitted(LimitExceeded(openSessions)) and records nothing (§1.4 L627, L1104; Appendix A L3361: 10,000; TesseraProfile openSessionsAtAHome), which a run may scale and must report (withOpenSessions:; decision T64; TM6's slice 6e). dispatchMode is how the home's outbox items leave it (§6.4.5; TM6's slice 6h): #none, as in Phase 0a, where no item leaves the outbox and the leader asks no journal (§7.3 L2512), the default, which every run before the slice had; or #nonProduction, where its leader registers each item with the test journal of NonProduction mode, dispatches it to the test recipient and compacts it once it is resolved and acknowledged (TesseraDispatcher; its port's wantDispatch:), which a run sets (withDispatchMode:). Edition 18's outbox item has no field for the mode an item was committed under (L1789): the configuration's holds for every item of the home, and a run does not change it. ledgerVariant is nil, the ledger of elapsed time as §1.5 states it, or one of the broken ledgers that §7.3 'Leaders that do not stay' (L2529) or 'A delayed anchor' (L2534, L2537) must catch (TM6's slices 6d2b and 6n), which only a test sets (withLedgerVariant:): #doublesFromTheTermsStart, a leader that ticks at the start of its term while nothing waits and doubles its offsets from that tick alone, so that waiting which begins later starts none; #creditsAcrossLeaders, a ledger that credits the difference between the readings of ticks of two terms; #ticksOncePerInterval, a leader that ticks once in each interval from the tick at which waiting began, never at the doubling offsets; #anchorsAtTheProposal, a ledger whose record of a compaction's disposition takes the credited time as the compaction is applied for its baseline — the reading of the last tick before it, taken before the compaction was proposed —, in place of the first tick whose committed position covers it; #anchorsAtTheNewLeadersFirstTick, a ledger that takes the first tick of a term as the anchor of every record that has none, whatever its committed position, as if the compaction of an earlier term that commits with it were covered by it (L2537), and which ticks at its start, as #ticksAtItsStart does; #includesBeforeVerifying, a leader that records an inclusion on one verified copy, before it holds the verifications that make the manifest qualify. ledgerVariant may also be #ticksAtItsStart, no broken ledger but a leader that ticks at the start of its term, before its readiness entry, as §1.5 allows, where the port's leader ticks only once it is ready (TesseraHome ensureReady): L2537 draws its new leader so. No gate run sets one. suite and issuerKey are the deployment's trust suite and its issuer's public key (withSuite:issuerKey:; §6.5.3; TM7's slice 7d), under which the home verifies statements and the credentials that travel with a supplier's answers: the open suite TS-0 and no key, unless given. Every copy is made by copyWith:, which carries every field."
Class {
	#name : #TesseraHomeConfiguration,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #home, #timeline, #group, #rootClass, #classNames, #lowSerial, #highSerial, #lowEffect, #highEffect, #manifest, #credential, #floor, #blockSerials, #blockEffects, #reserveSerials, #reserveEffects, #queuePositions, #groupBound, #tickInterval, #rateBound, #retireAfter, #inclusionLag, #dispositionPeriod, #dispositionBound, #outboxQuota, #maxBatch, #stagedBytes, #stagingPlaces, #stagingDeadline, #observationOids, #cacheBytes, #dependencySet, #privateObjects, #privateHeap, #certificationEvery, #certificationCount, #openSessions, #dispatchMode, #ledgerVariant, #groupOutboxQuota, #suite, #issuerKey, #lineage, #incarnation ],
	#equalityKey : [ #home, #timeline, #group, #rootClass, #classNames, #lowSerial, #highSerial, #lowEffect, #highEffect, #manifest, #credential, #floor, #blockSerials, #blockEffects, #reserveSerials, #reserveEffects, #queuePositions, #groupBound, #tickInterval, #rateBound, #retireAfter, #inclusionLag, #dispositionPeriod, #dispositionBound, #outboxQuota, #maxBatch, #stagedBytes, #stagingPlaces, #stagingDeadline, #observationOids, #cacheBytes, #dependencySet, #privateObjects, #privateHeap, #certificationEvery, #certificationCount, #openSessions, #dispatchMode, #ledgerVariant, #groupOutboxQuota, #suite, #issuerKey, #lineage, #incarnation ],
	#category : 'Tessera-Homes'
}

{ #category : #'instance creation' }
TesseraHomeConfiguration class >> home: aHome timeline: aTimeline group: aGroup root: aClassName classes: someClassNames serials: aRange manifest: someBytes credential: credentialBytes floor: floorBytes [
	"A home without effect IDs: effect-producing work is not admitted (AllocationExhausted, §6.4.1)."
	^ self home: aHome timeline: aTimeline group: aGroup root: aClassName classes: someClassNames serials: aRange effects: #(1 0) manifest: someBytes credential: credentialBytes floor: floorBytes
]

{ #category : #accessing }
TesseraHomeConfiguration >> classNames [
	^ classNames
]

{ #category : #accessing }
TesseraHomeConfiguration >> credential [
	^ credential
]

{ #category : #accessing }
TesseraHomeConfiguration >> floor [
	^ floor
]

{ #category : #accessing }
TesseraHomeConfiguration >> group [
	^ group
]

{ #category : #accessing }
TesseraHomeConfiguration >> highSerial [
	^ highSerial
]

{ #category : #accessing }
TesseraHomeConfiguration >> home [
	^ home
]

{ #category : #accessing }
TesseraHomeConfiguration >> lowSerial [
	^ lowSerial
]

{ #category : #accessing }
TesseraHomeConfiguration >> manifest [
	^ manifest
]

{ #category : #accessing }
TesseraHomeConfiguration >> rootClass [
	^ rootClass
]

{ #category : #accessing }
TesseraHomeConfiguration >> timeline [
	^ timeline
]

{ #category : #'instance creation' }
TesseraHomeConfiguration class >> home: aHome timeline: aTimeline group: aGroup root: aClassName classes: someClassNames serials: aRange effects: anEffectRange manifest: someBytes credential: credentialBytes floor: floorBytes [
	"aRange and anEffectRange are { low. high }, as the authority's reservations answer them."
	^ self basicNew
		setHome: aHome timeline: aTimeline group: aGroup root: aClassName classes: someClassNames asArray asReadOnlyCopy serials: aRange effects: anEffectRange manifest: someBytes credential: credentialBytes floor: floorBytes;
		complete
]

{ #category : #accessing }
TesseraHomeConfiguration >> highEffect [
	^ highEffect
]

{ #category : #accessing }
TesseraHomeConfiguration >> lowEffect [
	^ lowEffect
]

{ #category : #initialization }
TesseraHomeConfiguration >> setHome: aHome timeline: aTimeline group: aGroup root: aClassName classes: someClassNames serials: aRange effects: anEffectRange manifest: someBytes credential: credentialBytes floor: floorBytes [
	home := aHome.
	timeline := aTimeline.
	group := aGroup.
	rootClass := aClassName.
	classNames := someClassNames.
	lowSerial := aRange first.
	highSerial := aRange last.
	lowEffect := anEffectRange first.
	highEffect := anEffectRange last.
	manifest := someBytes.
	credential := credentialBytes.
	floor := floorBytes.
	blockSerials := TesseraProfile oidBlock.
	blockEffects := TesseraProfile effectIdBlock.
	reserveSerials := TesseraProfile privateAllocationObjects.
	reserveEffects := TesseraProfile effectsPerRequest.
	queuePositions := TesseraProfile attemptQueuePositions.
	groupBound := TesseraProfile waitingAttemptsPerKey.
	tickInterval := TesseraProfile tickIntervalMicros.
	rateBound := TesseraProfile timerRateBound.
	retireAfter := TesseraProfile retireMicros.
	inclusionLag := TesseraProfile inclusionLagMicros.
	dispositionPeriod := TesseraProfile dispositionPeriodMicros.
	dispositionBound := TesseraProfile dispositionBound.
	outboxQuota := TesseraProfile outboxQuota.
	groupOutboxQuota := TesseraProfile groupOutboxQuota.
	maxBatch := TesseraProfile maxBatch.
	stagedBytes := TesseraProfile stagedBytes.
	stagingPlaces := TesseraProfile stagingPlaces.
	stagingDeadline := TesseraProfile stagingDeadlineMicros.
	observationOids := TesseraProfile observationOids.
	cacheBytes := 0.
	dependencySet := TesseraProfile dependencySet.
	privateObjects := TesseraProfile privateAllocationObjects.
	privateHeap := TesseraProfile privateAllocationHeap.
	certificationEvery := TesseraProfile certificationIntervalMicros.
	certificationCount := TesseraProfile certificationCount.
	openSessions := TesseraProfile openSessionsAtAHome.
	dispatchMode := #none.
	ledgerVariant := nil.
	suite := TesseraOpenSuite open.
	issuerKey := nil.
	lineage := 1.
	incarnation := 1
]

{ #category : #copying }
TesseraHomeConfiguration >> withBlocksOf: aSerialCount effects: anEffectCount reserving: aSerialReserve and: anEffectReserve [
	"This configuration with blocks of aSerialCount OIDs and anEffectCount effect IDs, a leader holding aSerialReserve OIDs and anEffectReserve effect IDs before it admits a turn: the shrunk blocks of a gate run (Appendix A, Identity reservations)."
	^ self copyWith: [ :copy | copy setBlocksOf: aSerialCount effects: anEffectCount reserving: aSerialReserve and: anEffectReserve ]
]

{ #category : #initialization }
TesseraHomeConfiguration >> setBlocksOf: aSerialCount effects: anEffectCount reserving: aSerialReserve and: anEffectReserve [
	blockSerials := aSerialCount.
	blockEffects := anEffectCount.
	reserveSerials := aSerialReserve.
	reserveEffects := anEffectReserve
]

{ #category : #accessing }
TesseraHomeConfiguration >> blockSerials [
	^ blockSerials
]

{ #category : #accessing }
TesseraHomeConfiguration >> blockEffects [
	^ blockEffects
]

{ #category : #accessing }
TesseraHomeConfiguration >> reserveSerials [
	^ reserveSerials
]

{ #category : #accessing }
TesseraHomeConfiguration >> reserveEffects [
	^ reserveEffects
]

{ #category : #copying }
TesseraHomeConfiguration >> withQueueOf: aPositionCount groupsOf: aGroupBound [
	"This configuration with an attempt queue of aPositionCount positions and waiting groups of at most aGroupBound members: the scaled service envelope of a gate run (Appendix A)."
	^ self copyWith: [ :copy | copy setQueueOf: aPositionCount groupsOf: aGroupBound ]
]

{ #category : #initialization }
TesseraHomeConfiguration >> setQueueOf: aPositionCount groupsOf: aGroupBound [
	queuePositions := aPositionCount.
	groupBound := aGroupBound
]

{ #category : #accessing }
TesseraHomeConfiguration >> queuePositions [
	^ queuePositions
]

{ #category : #accessing }
TesseraHomeConfiguration >> groupBound [
	^ groupBound
]

{ #category : #accessing }
TesseraHomeConfiguration >> rateBound [
	"The timer's rate bound against real time; every credited span is divided by it (§1.5)."
	^ rateBound
]

{ #category : #initialization }
TesseraHomeConfiguration >> setTicksOf: someMicros rateBound: aRate [
	tickInterval := someMicros.
	rateBound := aRate
]

{ #category : #accessing }
TesseraHomeConfiguration >> tickInterval [
	"The ledger's tick interval in microseconds (§1.5)."
	^ tickInterval
]

{ #category : #copying }
TesseraHomeConfiguration >> withTicksOf: someMicros rateBound: aRate [
	"This configuration with a tick interval of someMicros microseconds and a timer rate bound of aRate (a number at least 1): a gate run's scaled interval, which it must report (Appendix A, Elapsed-time evidence)."
	^ self copyWith: [ :copy | copy setTicksOf: someMicros rateBound: aRate ]
]

{ #category : #copying }
TesseraHomeConfiguration >> withRetirementAfter: retireMicros inclusionLag: lagMicros [
	"This configuration with T_retire of retireMicros and an inclusion lag bound of lagMicros microseconds: a gate run's scaled values (T_retire no less than 60 seconds), which it must report (Appendix A)."
	^ self copyWith: [ :copy | copy setRetireAfter: retireMicros inclusionLag: lagMicros ]
]

{ #category : #initialization }
TesseraHomeConfiguration >> setRetireAfter: retireMicros inclusionLag: lagMicros [
	retireAfter := retireMicros.
	inclusionLag := lagMicros
]

{ #category : #accessing }
TesseraHomeConfiguration >> retireAfter [
	"T_retire in microseconds (§1.5 condition 3)."
	^ retireAfter
]

{ #category : #accessing }
TesseraHomeConfiguration >> inclusionLag [
	"The inclusion lag bound in microseconds (§1.5)."
	^ inclusionLag
]

{ #category : #copying }
TesseraHomeConfiguration >> withDispositionsFor: periodMicros bound: someUnits [
	"This configuration with a disposition period of periodMicros microseconds and a disposition bound of someUnits units of 8 bytes: a gate run's scaled values (the period no less than 60 seconds), which it must report (Appendix A, Session dispositions)."
	^ self copyWith: [ :copy | copy setDispositionsFor: periodMicros bound: someUnits ]
]

{ #category : #initialization }
TesseraHomeConfiguration >> setDispositionsFor: periodMicros bound: someUnits [
	dispositionPeriod := periodMicros.
	dispositionBound := someUnits
]

{ #category : #accessing }
TesseraHomeConfiguration >> dispositionPeriod [
	"The disposition period in microseconds (§1.5; Appendix A: 30 days)."
	^ dispositionPeriod
]

{ #category : #accessing }
TesseraHomeConfiguration >> dispositionBound [
	"The disposition bound in units of 8 bytes (§1.5; Appendix A: 65,536)."
	^ dispositionBound
]

{ #category : #copying }
TesseraHomeConfiguration >> copyWith: aBlock [
	"A copy of this configuration, every field carried, with what aBlock sets on it before it is completed: the one way the copying methods make theirs."
	| copy |
	copy := self class basicNew.
	copy
		setHome: home timeline: timeline group: group root: rootClass classes: classNames serials: { lowSerial. highSerial } effects: { lowEffect. highEffect } manifest: manifest credential: credential floor: floor;
		setBlocksOf: blockSerials effects: blockEffects reserving: reserveSerials and: reserveEffects;
		setQueueOf: queuePositions groupsOf: groupBound;
		setTicksOf: tickInterval rateBound: rateBound;
		setRetireAfter: retireAfter inclusionLag: inclusionLag;
		setDispositionsFor: dispositionPeriod bound: dispositionBound;
		setOutboxQuota: outboxQuota;
		setGroupOutboxQuota: groupOutboxQuota;
		setMaxBatch: maxBatch;
		setStagedBytes: stagedBytes places: stagingPlaces deadline: stagingDeadline;
		setObservationOids: observationOids;
		setCacheBytes: cacheBytes;
		setDependencySet: dependencySet;
		setPrivateObjects: privateObjects;
		setPrivateHeap: privateHeap;
		setCertificationEvery: certificationEvery count: certificationCount;
		setOpenSessions: openSessions;
		setDispatchMode: dispatchMode;
		setLedgerVariant: ledgerVariant;
		setSuite: suite issuerKey: issuerKey;
		setLineage: lineage;
		setIncarnation: incarnation.
	aBlock value: copy.
	^ copy complete
]

{ #category : #initialization }
TesseraHomeConfiguration >> setOutboxQuota: aByteCount [
	outboxQuota := aByteCount
]

{ #category : #initialization }
TesseraHomeConfiguration >> setMaxBatch: aCount [
	maxBatch := aCount
]

{ #category : #accessing }
TesseraHomeConfiguration >> outboxQuota [
	^ outboxQuota
]

{ #category : #accessing }
TesseraHomeConfiguration >> maxBatch [
	^ maxBatch
]

{ #category : #copying }
TesseraHomeConfiguration >> withOutboxQuota: aByteCount [
	"This configuration with an outbox quota of aByteCount bytes of pending items: a gate run's scaled value, which it must report (Appendix A, Outbox quota)."
	^ self copyWith: [ :copy | copy setOutboxQuota: aByteCount ]
]

{ #category : #copying }
TesseraHomeConfiguration >> withMaxBatch: aCount [
	"This configuration with entries of at most aCount requests (Appendix A, Batching). Home batches (§1.2) are optional in Phase 0 and not built: any other value than 1 is refused."
	aCount = 1 ifFalse: [ ^ self error: 'home batches (maxBatch above 1) are not built; maxBatch is 1 (Appendix A, Batching)' ].
	^ self copyWith: [ :copy | copy setMaxBatch: aCount ]
]

{ #category : #initialization }
TesseraHomeConfiguration >> setStagedBytes: aByteCount places: aPlaceCount deadline: someMicros [
	stagedBytes := aByteCount.
	stagingPlaces := aPlaceCount.
	stagingDeadline := someMicros
]

{ #category : #accessing }
TesseraHomeConfiguration >> stagedBytes [
	"The staged-byte bound on what one binding declares (§1.2 rule 6)."
	^ stagedBytes
]

{ #category : #accessing }
TesseraHomeConfiguration >> stagingDeadline [
	"The staging deadline in microseconds, from the start of each pass of an attempt's staging (§1.2 rule 6)."
	^ stagingDeadline
]

{ #category : #accessing }
TesseraHomeConfiguration >> stagingPlaces [
	"The number of the leader's staging places (§1.2 rule 8)."
	^ stagingPlaces
]

{ #category : #copying }
TesseraHomeConfiguration >> withStagedBytes: aByteCount places: aPlaceCount deadline: someMicros [
	"This configuration with a staged-byte bound of aByteCount, aPlaceCount staging places and a staging deadline of someMicros microseconds (§1.2 rules 6 and 8): a gate run's scaled values, which it must report (Appendix A, Staged bytes per binding, Staging places, Staging deadline)."
	^ self copyWith: [ :copy | copy setStagedBytes: aByteCount places: aPlaceCount deadline: someMicros ]
]

{ #category : #accessing }
TesseraHomeConfiguration >> observationOids [
	"k, the OIDs one request for observations of publication or one lookup names at most (§2.3, 'What a request names')."
	^ observationOids
]

{ #category : #initialization }
TesseraHomeConfiguration >> setObservationOids: aCount [
	observationOids := aCount
]

{ #category : #copying }
TesseraHomeConfiguration >> withObservationOids: aCount [
	"This configuration with k, the OIDs one request for observations of publication or one lookup names at most, scaled to aCount (§2.3, 'What a request names'): a gate run's value, which it must report, so that more attempts await a home than one request names with a queue of a few dozen positions (TM5's slice 5e5b)."
	^ self copyWith: [ :copy | copy setObservationOids: aCount ]
]

{ #category : #accessing }
TesseraHomeConfiguration >> cacheBytes [
	"The room of the leader's optional cache of verified objects and facts, counted as staging counts them; 0 for none, the default (§1.2 rule 8, 'An optional cache'; TM5's slice 5f)."
	^ cacheBytes
]

{ #category : #initialization }
TesseraHomeConfiguration >> setCacheBytes: aByteCount [
	cacheBytes := aByteCount
]

{ #category : #copying }
TesseraHomeConfiguration >> withCacheBytes: aByteCount [
	"This configuration with a cache of verified objects and facts of aByteCount bytes at its leader, none at 0 (§1.2 rule 8, 'An optional cache': nothing is promised of it; Appendix A allows 12 MiB of the staging memory, TesseraProfile stagingCacheBytes): a run's value, which it must report (TM5's slice 5f)."
	^ self copyWith: [ :copy | copy setCacheBytes: aByteCount ]
]

{ #category : #accessing }
TesseraHomeConfiguration >> dependencySet [
	"The most objects a turn's dependency set may hold (§1.3 L582; Appendix A L3332: 10,000, TesseraProfile dependencySet, unless a run scales it; slice 5q)."
	^ dependencySet
]

{ #category : #initialization }
TesseraHomeConfiguration >> setDependencySet: aCount [
	dependencySet := aCount
]

{ #category : #copying }
TesseraHomeConfiguration >> withDependencySet: aCount [
	"This configuration with the dependency set's bound scaled to aCount objects (§1.3 L582; Appendix A L3332: 10,000): a run's value, which it must report, so that a case at the bound need not publish 10,000 objects in one turn (slice 5q)."
	^ self copyWith: [ :copy | copy setDependencySet: aCount ]
]

{ #category : #accessing }
TesseraHomeConfiguration >> privateObjects [
	"The most remote objects a turn may make (Appendix A, Private allocation: 10,000, TesseraProfile privateAllocationObjects, unless a run scales it)."
	^ privateObjects
]

{ #category : #initialization }
TesseraHomeConfiguration >> setPrivateObjects: aCount [
	privateObjects := aCount
]

{ #category : #copying }
TesseraHomeConfiguration >> withPrivateObjects: aCount [
	"This configuration with the bound on the remote objects a turn may make scaled to aCount (Appendix A, Private allocation: 10,000): a run's value, which it must report."
	^ self copyWith: [ :copy | copy setPrivateObjects: aCount ]
]

{ #category : #accessing }
TesseraHomeConfiguration >> privateHeap [
	"The most bytes of ManyTalk's heap that a turn may allocate, its home's own work aside (Appendix A, Private allocation: TesseraProfile privateAllocationHeap, unless a run scales it)."
	^ privateHeap
]

{ #category : #initialization }
TesseraHomeConfiguration >> setPrivateHeap: aByteCount [
	privateHeap := aByteCount
]

{ #category : #copying }
TesseraHomeConfiguration >> withPrivateHeap: aByteCount [
	"This configuration with the bound on what a turn allocates in the heap scaled to aByteCount bytes: a run's value, which it must report."
	^ self copyWith: [ :copy | copy setPrivateHeap: aByteCount ]
]

{ #category : #accessing }
TesseraHomeConfiguration >> certificationCount [
	"How many sessions closed at the home outside certified coverage since the last request make a leader ask at once, when it is passed (§1.5 L882; Appendix A L3362: 1,024)."
	^ certificationCount
]

{ #category : #accessing }
TesseraHomeConfiguration >> certificationEvery [
	"The longest a leader goes without asking the identity authority for certification, in microseconds on its clock (§1.5 L882; Appendix A L3362: 6 hours)."
	^ certificationEvery
]

{ #category : #initialization }
TesseraHomeConfiguration >> setCertificationEvery: someMicros count: aCount [
	certificationEvery := someMicros.
	certificationCount := aCount
]

{ #category : #copying }
TesseraHomeConfiguration >> withCertificationEvery: someMicros count: aCount [
	"This configuration with the leader asking the identity authority for certification at least every someMicros microseconds, and at once when more than aCount sessions have been closed at the home outside certified coverage since it last asked (§1.5 L882; Appendix A L3362: 6 hours and 1,024): a gate run's scaled values, the interval with T_retire, which it must report (TM6's slice 6c)."
	^ self copyWith: [ :copy | copy setCertificationEvery: someMicros count: aCount ]
]

{ #category : #initialization }
TesseraHomeConfiguration >> setOpenSessions: aCount [
	openSessions := aCount
]

{ #category : #accessing }
TesseraHomeConfiguration >> openSessions [
	"The most sessions the home may hold recorded and open there; at that many a first use of another session is refused NotAdmitted(LimitExceeded(openSessions)) (§1.4 L627; Appendix A L3361: 10,000, TesseraProfile openSessionsAtAHome, unless a run scales it; TM6's slice 6e)."
	^ openSessions
]

{ #category : #copying }
TesseraHomeConfiguration >> withOpenSessions: aCount [
	"This configuration with the bound on the sessions recorded and open at the home scaled to aCount (§1.4 L627; Appendix A L3361: 10,000): a run's value, which it must report, so that a case at the bound need not record 10,000 sessions (decision T64; TM6's slice 6e)."
	^ self copyWith: [ :copy | copy setOpenSessions: aCount ]
]

{ #category : #accessing }
TesseraHomeConfiguration >> dispatchMode [
	"#none (Phase 0a: no item leaves the outbox) or #nonProduction (the test journal and recipient; §6.4.5)."
	^ dispatchMode
]

{ #category : #accessing }
TesseraHomeConfiguration >> dispatchesItems [
	"Whether the leader registers and dispatches the home's outbox items (§6.4.5; TM6's slice 6h)."
	^ dispatchMode = #nonProduction
]

{ #category : #initialization }
TesseraHomeConfiguration >> setDispatchMode: aSymbol [
	dispatchMode := aSymbol
]

{ #category : #copying }
TesseraHomeConfiguration >> withDispatchMode: aSymbol [
	"A copy with the dispatch mode aSymbol, #none or #nonProduction (§6.4.5)."
	(#(#none #nonProduction) includes: aSymbol) ifFalse: [ ^ Error signal: 'a dispatch mode is #none or #nonProduction' ].
	^ self copyWith: [ :copy | copy setDispatchMode: aSymbol ]
]

{ #category : #initialization }
TesseraHomeConfiguration >> setLedgerVariant: aSymbol [
	ledgerVariant := aSymbol
]

{ #category : #accessing }
TesseraHomeConfiguration >> ledgerVariant [
	"nil, the ledger of elapsed time as §1.5 states it, or the broken variant a test set (withLedgerVariant:; §7.3 L2529)."
	^ ledgerVariant
]

{ #category : #copying }
TesseraHomeConfiguration >> withLedgerVariant: aSymbol [
	"A copy whose ledger of elapsed time is the broken variant aSymbol, which §7.3 'Leaders that do not stay' (L2529) or 'A delayed anchor' (L2534, L2537) must catch (TM6's slices 6d2b and 6n): #doublesFromTheTermsStart, #creditsAcrossLeaders, #ticksOncePerInterval, #anchorsAtTheProposal, #anchorsAtTheNewLeadersFirstTick (which ticks at its start, too) or #includesBeforeVerifying; or #ticksAtItsStart, a leader that also ticks at the start of its term, before its readiness entry, as §1.5 allows; nil for the ledger as the port runs it. Only a test sets one."
	(#(nil #doublesFromTheTermsStart #creditsAcrossLeaders #ticksOncePerInterval #anchorsAtTheProposal #anchorsAtTheNewLeadersFirstTick #includesBeforeVerifying #ticksAtItsStart) includes: aSymbol) ifFalse: [ ^ Error signal: 'no such ledger variant' ].
	^ self copyWith: [ :copy | copy setLedgerVariant: aSymbol ]
]

{ #category : #initialization }
TesseraHomeConfiguration >> setGroupOutboxQuota: aByteCount [
	groupOutboxQuota := aByteCount
]

{ #category : #accessing }
TesseraHomeConfiguration >> groupOutboxQuota [
	"The bytes of outbox items the homes of this home's group may hold together (§2.4 L1031; Appendix A: 256 MiB per group), which its voter, as leader, accounts for across them (TesseraOutboxAccount; TM6's slice 6i)."
	^ groupOutboxQuota
]

{ #category : #copying }
TesseraHomeConfiguration >> withOutboxQuota: aByteCount group: aGroupByteCount [
	"This configuration with an outbox quota of aByteCount bytes for the home and aGroupByteCount for its group, which every home of the group is given alike: a run's scaled values, which it must report with their ratio (Appendix A, Outbox quota; §2.4 L1107; TM6's slice 6i)."
	^ self copyWith: [ :copy |
		copy setOutboxQuota: aByteCount.
		copy setGroupOutboxQuota: aGroupByteCount ]
]

{ #category : #initialization }
TesseraHomeConfiguration >> setSuite: aSuite issuerKey: aPublicKeyOrNil [
	suite := aSuite.
	issuerKey := aPublicKeyOrNil
]

{ #category : #accessing }
TesseraHomeConfiguration >> suite [
	"The trust suite of the deployment (TesseraTrustSuite), under which the home verifies what others signed: the open suite TS-0, unless withSuite:issuerKey: gave another."
	^ suite
]

{ #category : #accessing }
TesseraHomeConfiguration >> issuerKey [
	"The public key of the lineage's issuer, under which the home verifies a machine credential that travels with an answer; nil under the open suite."
	^ issuerKey
]

{ #category : #copying }
TesseraHomeConfiguration >> withSuite: aSuite issuerKey: aPublicKeyOrNil [
	"This configuration in a deployment under aSuite, whose issuer has the public key aPublicKeyOrNil (§6.5.3; TM7's slice 7d). Only the open suite, which signs nothing, goes without a key: under any other a credential that nobody could check would pass for a good one."
	(aPublicKeyOrNil isNil and: [ aSuite suiteNumber > 0 ]) ifTrue: [ ^ TesseraTrustRefused new signal: 'a suite that signs, and no issuer''s key' ].
	^ self copyWith: [ :copy | copy setSuite: aSuite issuerKey: aPublicKeyOrNil ]
]

{ #category : #accessing }
TesseraHomeConfiguration >> lineage [
	"The recovery lineage in which this home's group serves (§6.4.3), as the identity authority says; 1 unless inLineage: gave another. A replica whose applied state is of an earlier one answers nothing until the fence is installed in it (TesseraHome isBehindItsFence)."
	^ lineage
]

{ #category : #initialization }
TesseraHomeConfiguration >> setLineage: aNumber [
	lineage := aNumber
]

{ #category : #copying }
TesseraHomeConfiguration >> inLineage: aNumber [
	"This configuration in recovery lineage aNumber (TM9's slice 9c): its reservations, its credential and its floor are that lineage's."
	^ self copyWith: [ :copy | copy setLineage: aNumber ]
]

{ #category : #accessing }
TesseraHomeConfiguration >> incarnation [
	"The home's allocation incarnation, whose first reservations my serials and effect IDs are (§1.1.1): 1, and another in each later lineage, since a restoration abandons what the one before had reserved. A leader names it as it asks for a further range (TesseraHome askForFurtherRanges)."
	^ incarnation
]

{ #category : #initialization }
TesseraHomeConfiguration >> setIncarnation: aNumber [
	incarnation := aNumber
]

{ #category : #copying }
TesseraHomeConfiguration >> inLineage: aNumber incarnation: anIncarnation [
	"This configuration in recovery lineage aNumber (inLineage:), its reservations those of the home's allocation incarnation anIncarnation (TesseraAuthority incarnationOf:)."
	^ self copyWith: [ :copy | copy setLineage: aNumber; setIncarnation: anIncarnation ]
]

{ #category : #copying }
TesseraHomeConfiguration >> inGroup: aGroupName [
	"This configuration over another group's log: what a backup is replayed with, whose entries make identifiers of transitions out of the log's name (TesseraBackup copiesAtMyEndFor:)."
	^ self copyWith: [ :copy | copy setGroup: aGroupName ]
]

{ #category : #initialization }
TesseraHomeConfiguration >> setGroup: aGroupName [
	group := aGroupName
]
