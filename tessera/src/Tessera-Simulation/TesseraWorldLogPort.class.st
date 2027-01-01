"I am a home replica's port to its voter in a simulated world (the TESSERA session's TM2 world design), an object of the home's actor. Every call names my replica, { node. home } (TesseraWorld replicaOf:home:; several homes in one group since TM5's slice 5a2), and the incarnation of its voter. A question to the voter is a message to the world with a reply cell, a SharedQueue the home then waits on: propose:home:payload:term:whileWaiting: (the home yields the baton while its entry waits; answered { index. term } once committed, or #lost, which I signal as TesseraLeadershipLost; a wake of the ledger's schedule that falls due meanwhile comes on the same cell with the baton, { #wake. token }, and goes to the block, after which the baton goes back with the entry still waiting, since a tick may be proposed while an entry of the home is unresolved, TM5's slice 5e5a), leaderTermFor: (the voter's term when it leads, else #notLeader), leaderHint, committedIndex, entriesFrom: (the committed entries, every home's, verified, or #compacted when the voter's log dropped some of them with a compacted prefix), blocksOf:after: (the payloads of a home's allocation blocks in the voter's log after an index, committed or not, or #compacted: a new leader takes its block above them, TesseraHome ensureReady), and for full checkpoints (TM4's slice 4b) storeCheckpoint:home:cut:, holders and storedCheckpointOf: (the copy of a home the voter's store holds; a copy per home since TM5's slice 5a1). proposeTickFor:, the ledger's tick (§1.5), and proposeInclusion: are questions too, answered at once with the position the voter appended the entry at, or nil, nobody waiting for its commit, so that the home's next entry names the revision it will be applied at (TesseraHome nextRevision; TM5's slice 5e5a). reply:delivery:, yield and crashed tell the world without waiting, and so do the ledger's wakeAfter:token: (§1.5) and compactThrough: (the voter's store drops its log's prefix through an inclusion record's cut, TM4's slice 4b2), and wantRange:, a request for a further range of the home's reservations that the world carries to the identity authority, its answer coming back as worldRangeGranted: (TM4's slice 4f5), and fetch:home:token:, a staging's fetch that the world carries to a replica of the fetched object's home on my voter, its answer coming back as worldFetched:token: (TM5's slice 5b3); groupOf: asks the world for the group the static directory places a home in. Crash points are armed in me (arm:) and checked here (crashPoint:), so that the home asks nothing of the world from inside a transaction, where an actor's send is refused.

A reply cell is a SharedQueue for one process on each side, which needs no transaction: I make it for one question, the world answers on it in its turns, which come one after the other, and the turn that asked is the only one that takes."
Class {
	#name : #TesseraWorldLogPort,
	#superclass : #IdentityObject,
	#instVars : [ 'world', 'node', 'home', 'replica', 'incarnation', 'armed' ],
	#category : 'Tessera-Simulation'
}

{ #category : #faults }
TesseraWorldLogPort >> arm: aName [
	armed add: aName.
	^ aName
]

{ #category : #private }
TesseraWorldLogPort >> ask: aSelector with: someArguments [
	"Send to the world with a reply cell and wait for the answer."
	| queue |
	queue := SharedQueue new: 1 producers: #one consumers: #one.
	world send: aSelector withArguments: (someArguments , { queue reference }) asReadOnlyCopy.
	^ queue next
]

{ #category : #reading }
TesseraWorldLogPort >> committedIndex [
	^ self ask: #committedIndexOf:incarnation:replyTo: with: { replica. incarnation }
]

{ #category : #faults }
TesseraWorldLogPort >> crashPoint: aName [
	"#crash once for each time aName was armed, #continue otherwise."
	(armed includes: aName) ifFalse: [ ^ #continue ].
	armed remove: aName.
	^ #crash
]

{ #category : #world }
TesseraWorldLogPort >> crashed [
	world send: #crashedFrom:incarnation: withArguments: { replica. incarnation } asReadOnlyCopy
]

{ #category : #reading }
TesseraWorldLogPort >> entriesFrom: anIndex [
	^ self ask: #entriesFrom:replica:incarnation:replyTo: with: { anIndex. replica. incarnation }
]

{ #category : #terms }
TesseraWorldLogPort >> leaderHint [
	^ self ask: #leaderHintOf:replyTo: with: { replica }
]

{ #category : #terms }
TesseraWorldLogPort >> leaderTermFor: aTermOrNil [
	"The voter's term when it leads, #notLeader otherwise; the home's own term plays no part."
	^ self ask: #leaderTermOf:incarnation:replyTo: with: { replica. incarnation }
]

{ #category : #world }
TesseraWorldLogPort >> reply: aResponse delivery: anId [
	world send: #reply:delivery:replica:incarnation: withArguments: { aResponse. anId. replica. incarnation } asReadOnlyCopy
]

{ #category : #world }
TesseraWorldLogPort >> yield [
	world send: #yieldFrom:incarnation: withArguments: { replica. incarnation } asReadOnlyCopy
]

{ #category : #world }
TesseraWorldLogPort >> yieldServing: aBoolean [
	"The home's turn that served its queue is over: the baton goes back, saying whether groups still wait in its queue."
	world send: #yieldFrom:incarnation:more: withArguments: { replica. incarnation. aBoolean } asReadOnlyCopy
]

{ #category : #ticks }
TesseraWorldLogPort >> proposeTickFor: aHome [
	"Have the voter, as leader, append a tick of aHome's ledger (§1.5), taking its commit index and then its timer's reading as it does; answers the tick's position { index. term }, or nil where nothing was appended (TesseraWorld proposeTick:replica:incarnation:replyTo:). Nobody waits for its commit, which the replica applies as it applies every entry."
	^ self ask: #proposeTick:replica:incarnation:replyTo: with: { aHome. replica. incarnation }
]

{ #category : #ticks }
TesseraWorldLogPort >> wakeAfter: someMicros token: aToken [
	"Have the home's actor woken once its voter's timer has run someMicros microseconds, with aToken (TesseraHome worldWake:; TesseraWorld wake:incarnation:afterReading:token:): on the voter's own timer, as a real home's wake is, whole ticks of a millisecond rounded up; at rate 1 that is someMicros of simulated time."
	world send: #wake:incarnation:afterReading:token: withArguments: { replica. incarnation. someMicros. aToken } asReadOnlyCopy
]

{ #category : #checkpoints }
TesseraWorldLogPort >> storeCheckpoint: someBytes home: aHome cut: anIndex [
	"Have the voter's store keep the home's checkpoint content as of cut anIndex: the manifest { home. cut. C } once verified, #refused when the store refuses it; TesseraCrash when this replica's incarnation is gone."
	| answer |
	answer := self ask: #storeCheckpoint:home:cut:replica:incarnation:replyTo: with: { someBytes. aHome. anIndex. replica. incarnation }.
	answer = #crashed ifTrue: [ ^ TesseraCrash new signal: 'node ' , node printString , ' is gone' ].
	^ answer
]

{ #category : #checkpoints }
TesseraWorldLogPort >> holders [
	"{ node. copy } for every verified copy the voter knows of, as leader, and { node. nil } for a voter it knows to hold none (TesseraRaftNode holders)."
	^ self ask: #holdersOf:incarnation:replyTo: with: { replica. incarnation }
]

{ #category : #checkpoints }
TesseraWorldLogPort >> proposeInclusion: someFields [
	"Have the voter, as leader, append an inclusion record (INC) for someFields { home. cut. C. holders }, taking its commit index and then its timer's reading as it does (the record carries a tick, §1.5); answers its position { index. term }, or nil where nothing was appended. Nobody waits for its commit."
	^ self ask: #proposeInclusion:replica:incarnation:replyTo: with: { someFields asReadOnlyCopy. replica. incarnation }
]

{ #category : #checkpoints }
TesseraWorldLogPort >> compactThrough: aCut [
	"Have the voter's store drop its log's prefix through aCut, my home's inclusion record's cut, where its verified copy of my home covers it, and only as far as its copy of every home of the group covers (§2.4, §5.1, L1015; TesseraWorld compactThrough:replica:incarnation:); nobody waits."
	world send: #compactThrough:replica:incarnation: withArguments: { aCut. replica. incarnation } asReadOnlyCopy
]

{ #category : #reading }
TesseraWorldLogPort >> blocksOf: aHome after: anIndex [
	"The payloads of aHome's allocation blocks in the voter's log after anIndex, committed or not, or #compacted (TesseraHome ensureReady: a new leader's block lies above them)."
	^ self ask: #blocksOf:after:replica:incarnation:replyTo: with: { aHome. anIndex. replica. incarnation }
]

{ #category : #reading }
TesseraWorldLogPort >> holdsEntryOf: aHome after: anIndex except: someTypes [
	"Whether the voter's log holds an entry of aHome after anIndex, committed or not, of a type that is not one of someTypes (TesseraHome holdsUndecidedWork)."
	^ self ask: #holdsEntryOf:after:except:replica:incarnation:replyTo: with: { aHome. anIndex. someTypes. replica. incarnation }
]

{ #category : #reservations }
TesseraWorldLogPort >> wantRange: aRequest [
	"Have the world ask the identity authority for a further range of the home's reservations, aRequest { home. kind. number. allocation incarnation } (TesseraHome askForFurtherRanges; TM4's slice 4f5), its answer delivered to this replica as worldRangeGranted:; nobody waits for it."
	world send: #wantRange:replica:incarnation: withArguments: { aRequest. replica. incarnation } asReadOnlyCopy
]

{ #category : #checkpoints }
TesseraWorldLogPort >> startOf: aHome [
	"The index after which every entry of aHome lies, where the voter's store holds no copy of it and none is missing, or nil."
	^ self ask: #startOf:replica:incarnation:replyTo: with: { aHome. replica. incarnation }
]

{ #category : #checkpoints }
TesseraWorldLogPort >> storedCheckpointOf: aHome [
	"The content of aHome's checkpoint the voter's store holds, verified as it is read, or nil."
	^ self ask: #storedCheckpointOf:replica:incarnation:replyTo: with: { aHome. replica. incarnation }
]

{ #category : #'instance creation' }
TesseraWorldLogPort class >> world: aWorld node: aNode home: aHome incarnation: anIncarnation [
	^ self new setWorld: aWorld node: aNode home: aHome incarnation: anIncarnation
]

{ #category : #initialization }
TesseraWorldLogPort >> setWorld: aWorld node: aNode home: aHome incarnation: anIncarnation [
	world := aWorld.
	node := aNode.
	home := aHome.
	replica := { aNode. aHome } asReadOnlyCopy.
	incarnation := anIncarnation.
	armed := Set new
]

{ #category : #staging }
TesseraWorldLogPort >> fetch: aFetch home: aHome token: aToken [
	"A stager's fetch { rootOid. limit. leastRevision }, a probe's among them, which the world carries to aHome's replica on my voter's machine (fetch:home:token:supplier: with the turn 0; §1.2 rule 5); its answer comes back as the home's worldFetched:token:. Answers nil: the fetch is on its way, and the home keeps the baton."
	^ self fetch: aFetch home: aHome token: aToken supplier: 0
]

{ #category : #staging }
TesseraWorldLogPort >> groupOf: aHome [
	"The number of the group the deployment's static directory places aHome in, which a supplier's role names ([1, group]), or nil for a home it does not record (TesseraWorld groupOf:replyTo:)."
	^ self ask: #groupOf:replyTo: with: { aHome }
]

{ #category : #staging }
TesseraWorldLogPort >> reading [
	"My voter's monotonic timer in whole microseconds (TesseraWorld readingOf:replyTo:), from which the leader measures how long a staging place is held (TesseraStaging holdReleasedAt:; TM5's slice 5d1)."
	^ self ask: #readingOf:replyTo: with: { node }
]

{ #category : #staging }
TesseraWorldLogPort >> observe: aRequest home: aHome token: aToken [
	"A staging leader's request for observations of publication (a TesseraObservationRequest; §2.3; TM5's slice 5e2), which the world carries to aHome's leader (TesseraWorld observe:home:token:replica:incarnation:); its answer, or #closed where its channel closes, comes back as the home's worldObserved:token:."
	world send: #observe:home:token:replica:incarnation: withArguments: { aRequest. aHome. aToken. replica. incarnation } asReadOnlyCopy.
	^ nil
]

{ #category : #staging }
TesseraWorldLogPort >> fetch: aFetch home: aHome token: aToken supplier: aTurn [
	"A stager's fetch { rootOid. limit. leastRevision } of the replica of aHome that aTurn places after the one on my voter's machine, the machines taken in turn (TesseraWorld fetch:home:token:supplier:replica:incarnation:; §1.2 rule 5, 'After an answer shows an OID published'; TM5's slice 5e2b); its answer comes back as the home's worldFetched:token:. Answers nil: the fetch is on its way, and the home keeps the baton."
	world send: #fetch:home:token:supplier:replica:incarnation: withArguments: { aFetch. aHome. aToken. aTurn. replica. incarnation } asReadOnlyCopy.
	^ nil
]

{ #category : #staging }
TesseraWorldLogPort >> lookUp: someOids token: aToken [
	"A staging leader's lookup at the identity authority of OIDs whose ranges no home it knows holds (§1.2 rule 5, 'An OID that no home holds'; TM5's slice 5e4a), which the world carries to the case's authority (TesseraWorld lookUp:token:replica:incarnation:); its answer, a TesseraLookupAnswer, or #closed where its channel closes, comes back as the home's worldLookedUp:token:."
	world send: #lookUp:token:replica:incarnation: withArguments: { someOids asArray asReadOnlyCopy. aToken. replica. incarnation } asReadOnlyCopy.
	^ nil
]

{ #category : #proposing }
TesseraWorldLogPort >> propose: aType home: aHome payload: someBytes term: aTermOrNil whileWaiting: aBlock [
	"Propose to the voter through the world and wait: { index. term } once committed; TesseraLeadershipLost when the voter left leadership first (#lost); TesseraLogExhausted when the voter's store has no room left for the entry's storage class (#exhausted, §2.4), nothing appended; TesseraCrash when this replica's incarnation is gone (#crashed), which ends its turn. While the entry waits, the world may hand the waiting turn a wake of the ledger's schedule, { #wake. token }, with the baton (TesseraWorld wakeWaiting:token:): aBlock takes the token, since a tick may be proposed while an entry of the home is unresolved (§1.2; TM5's slice 5e5a), and the baton goes back with the entry still waiting (yieldWaitingFrom:incarnation:)."
	| queue var answer |
	queue := SharedQueue new: 2 producers: #one consumers: #one.
	world send: #propose:home:payload:term:replica:incarnation:replyTo: withArguments: { aType. aHome. someBytes. aTermOrNil. replica. incarnation. queue reference } asReadOnlyCopy.
	answer := queue next.
	[ (answer isKindOf: Symbol) not and: [ answer first = #wake ] ] whileTrue: [
		aBlock value: answer last.
		world send: #yieldWaitingFrom:incarnation: withArguments: { replica. incarnation } asReadOnlyCopy.
		answer := queue next ].
	answer = #lost ifTrue: [ ^ TesseraLeadershipLost new signal: 'node ' , node printString , ' left leadership before its entry committed' ].
	answer = #exhausted ifTrue: [ ^ TesseraLogExhausted new signal: (TesseraProfile storageClassOf: aType) ].
	answer = #crashed ifTrue: [ ^ TesseraCrash new signal: 'node ' , node printString , ' is gone' ].
	^ answer
]

{ #category : #staging }
TesseraWorldLogPort >> rangeOf: anOid [
	"The record { home. low. high } of the first reservation the deployment's static directory records that holds anOid, or nil (TesseraWorld rangeOf:replyTo:; TESSERA v1.6, slice 5m)."
	^ self ask: #rangeOf:replyTo: with: { anOid }
]

{ #category : #sending }
TesseraWorldLogPort >> settled: aResult [
	"The home carried out an order (TesseraHome worldOrdered:): the world keeps its result."
	world send: #settled: withArguments: { aResult } asReadOnlyCopy
]

{ #category : #inspecting }
TesseraWorldLogPort >> wantCertification: aRequest [
	"Have the world ask the identity authority for the runs of sessions closed there, aRequest { home. low. limit. token } (TesseraHome askForCertificationIfDue; TM6's slice 6c), its answer delivered to this replica as worldCertified: { token. statements. more }, as wantRange: asks for a range."
	world send: #wantCertification:replica:incarnation: withArguments: { aRequest. replica. incarnation } asReadOnlyCopy
]

{ #category : #inspecting }
TesseraWorldLogPort >> wantDispatch: aRequest [
	"Have the world carry a request of the home's leader to the test journal or the test recipient, aRequest { home. target. operation. arguments. token. attempt } (TesseraHome ask:of:with:ids:attempt:; TM6's slice 6h), its answer delivered to this replica as worldDispatched: { token. reply }, as wantCertification: carries a request to the authority."
	world send: #wantDispatch:replica:incarnation: withArguments: { aRequest. replica. incarnation } asReadOnlyCopy
]

{ #category : #outbox }
TesseraWorldLogPort >> reserveOutbox: someBytes quota: aQuota [
	"Reserve the charge of my home's effectful transition within its group's outbox quota aQuota at the voter, as leader, before it is proposed (TesseraRaftNode reserveOutbox:home:quota:; §2.4 L1033; TM6's slice 6i): #reserved, #full, or #notLeader."
	^ self ask: #reserveOutbox:quota:replica:incarnation:replyTo: with: { someBytes. aQuota. replica. incarnation }
]

{ #category : #outbox }
TesseraWorldLogPort >> reportOutbox: someBytes [
	"My home's replica has applied outbox items of someBytes in all: the voter's account (TesseraRaftNode reportOutbox:home:) takes it, and the home's reservation is over. Answered once taken, so that a reservation that follows comes after it."
	^ self ask: #reportOutbox:replica:incarnation:replyTo: with: { someBytes. replica. incarnation }
]

{ #category : #outbox }
TesseraWorldLogPort >> releaseOutbox [
	"My home's reserved transition is resolved: the voter's account drops its reservation (TesseraRaftNode releaseOutbox:)."
	^ self ask: #releaseOutboxOf:incarnation:replyTo: with: { replica. incarnation }
]

{ #category : #ticks }
TesseraWorldLogPort >> noteWaitingEndedFor: aHome [
	"Tell the world that aHome's leader stopped ticking, nothing waiting on elapsed time any more (TesseraWorld noteWaitingEnded:replica:incarnation:replyTo:; TesseraHome endWaiting; TM6's slice 6n): a line of the run's log, answered at once."
	^ self ask: #noteWaitingEnded:replica:incarnation:replyTo: with: { aHome. replica. incarnation }
]
