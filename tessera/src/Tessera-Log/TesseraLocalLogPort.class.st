"I am a home replica's port to its group's log when the log is TM1's one-replica TesseraLocalLog actor (the TESSERA session's TM2 world design: a home reaches its log through a port, so that the same home runs over the local log and over a simulated group of replicas). Each of my messages is a request to the log actor, answered at once: propose:home:payload:term:whileWaiting: answers { index. term } of the committed entry, and its block, which takes a wake of the ledger's schedule that falls due while an entry waits on another port, is not used, since the one replica commits at once (TM5's slice 5e5a); beginTerm, the new term; committedIndex; entriesFrom:, the committed entries from an index, verified; blocksOf:after: answers none, since the one replica commits each entry as it appends it; crashPoint: answers #continue, since a local log injects no faults. The one-replica log keeps no ledger of elapsed time and no checkpoint (TM4's slices 4a and 4b): proposeTickFor: and proposeInclusion: do nothing and answer no position (nil), wakeAfter:token: and compactThrough: do nothing, storeCheckpoint:home:cut: is #refused, holders none and storedCheckpointOf: nil."
Class {
	#name : #TesseraLocalLogPort,
	#superclass : #IdentityObject,
	#instVars : [ 'log', 'proposer' ],
	#category : 'Tessera-Log'
}

{ #category : #'instance creation' }
TesseraLocalLogPort class >> on: aLogReference [
	^ self new setLog: aLogReference
]

{ #category : #terms }
TesseraLocalLogPort >> beginTerm [
	^ (log request: #beginTerm) observation value
]

{ #category : #reading }
TesseraLocalLogPort >> committedIndex [
	^ (log request: #committedIndex) observation value
]

{ #category : #faults }
TesseraLocalLogPort >> crashPoint: aName [
	"A local log injects no faults."
	^ #continue
]

{ #category : #reading }
TesseraLocalLogPort >> entriesFrom: anIndex [
	^ (log request: #entriesFrom: with: anIndex) observation value
]

{ #category : #initialization }
TesseraLocalLogPort >> setLog: aLogReference [
	log := aLogReference
]

{ #category : #terms }
TesseraLocalLogPort >> leaderTermFor: aTermOrNil [
	"The term this replica leads in: the one it began, or a new one when it holds none, or when another replica of its home, in a test, took the lead since (a replica on the local log leads from its first state-dependent admission on; §2.1, §1.1.1)."
	(aTermOrNil isNil or: [ proposer isNil ]) ifTrue: [ ^ aTermOrNil ifNil: [ self beginTerm ] ].
	^ (log request: #leads:in: withArguments: { proposer. aTermOrNil } asReadOnlyCopy) observation value ifTrue: [ aTermOrNil ] ifFalse: [ self beginTerm ]
]

{ #category : #faults }
TesseraLocalLogPort >> arm: aName [
	"A local log injects no faults: nothing to arm."
	^ aName
]

{ #category : #terms }
TesseraLocalLogPort >> leaderHint [
	"The one replica of a local log always leads: no other leader to name."
	^ nil
]

{ #category : #checkpoints }
TesseraLocalLogPort >> storeCheckpoint: someBytes home: aHome cut: anIndex [
	"TM1's one-replica log has no voters' stores: it keeps no checkpoint copy, so no manifest of its home qualifies (Appendix A asks for copies on two voters), nothing is retired or compacted, and nothing waits on elapsed time."
	^ #refused
]

{ #category : #checkpoints }
TesseraLocalLogPort >> holders [
	"No voter holds a copy (storeCheckpoint:home:cut:)."
	^ #()
]

{ #category : #checkpoints }
TesseraLocalLogPort >> proposeInclusion: someFields [
	"Nothing, so nil, no position: no manifest qualifies on TM1's one-replica log (storeCheckpoint:home:cut:)."
	^ nil
]

{ #category : #checkpoints }
TesseraLocalLogPort >> proposeTickFor: aHome [
	"Nothing, so nil, no position: on TM1's one-replica log nothing waits on elapsed time (storeCheckpoint:home:cut:), so its home never ticks."
	^ nil
]

{ #category : #checkpoints }
TesseraLocalLogPort >> wakeAfter: someMicros token: aToken [
	"Nothing: on TM1's one-replica log nothing waits on elapsed time (proposeTickFor:)."
	^ self
]

{ #category : #checkpoints }
TesseraLocalLogPort >> compactThrough: aCut [
	"TM1's one-replica log keeps no checkpoint and drops nothing."
	^ 0
]

{ #category : #reading }
TesseraLocalLogPort >> blocksOf: aHome after: anIndex [
	"None: the one replica's log commits each entry as it appends it, so every block is committed, and the home applies through the committed index before it takes a block (TesseraHome ensureReady)."
	^ #()
]

{ #category : #reading }
TesseraLocalLogPort >> holdsEntryOf: aHome after: anIndex except: someTypes [
	"No: the one replica's log commits each entry as it appends it, so none is undecided (TesseraHome holdsUndecidedWork)."
	^ false
]

{ #category : #reservations }
TesseraLocalLogPort >> wantRange: aRequest [
	"Nothing: TM1's one-replica log asks no identity authority for a further range (TM4's slice 4f5), so its home holds its configuration's reservations alone."
	^ self
]

{ #category : #checkpoints }
TesseraLocalLogPort >> startOf: aHome [
	"0: this log holds every entry."
	^ 0
]

{ #category : #checkpoints }
TesseraLocalLogPort >> storedCheckpointOf: aHome [
	"None: a replica on TM1's one-replica log recovers from the log alone."
	^ nil
]

{ #category : #staging }
TesseraLocalLogPort >> fetch: aFetch home: aHome token: aToken [
	"#unsupported: TM1's one-replica log reaches no replica of another home, so a staging that needs a fetch ends as an unstaged dependency (TesseraHome fetchNextFor:; §1.2 rule 3)."
	^ #unsupported
]

{ #category : #staging }
TesseraLocalLogPort >> groupOf: aHome [
	"nil: TM1's one-replica log knows no static directory."
	^ nil
]

{ #category : #staging }
TesseraLocalLogPort >> reading [
	"Nil: TM1's one-replica log has no timer, and no staging on it waits for a fetch (fetch:home:token:), so no place is held for any time worth measuring (TesseraStaging holdReleasedAt:; TM5's slice 5d1)."
	^ nil
]

{ #category : #staging }
TesseraLocalLogPort >> observe: aRequest home: aHome token: aToken [
	"#unsupported: TM1's one-replica log reaches no other home's leader, so a staging that awaits an observation of publication ends as an unstaged dependency (TesseraHome requestObservationsOf:; §2.3)."
	^ #unsupported
]

{ #category : #staging }
TesseraLocalLogPort >> fetch: aFetch home: aHome token: aToken supplier: aTurn [
	"#unsupported, as fetch:home:token: answers: TM1's one-replica log reaches no replica of another home, and so no other supplier of one (TM5's slice 5e2b)."
	^ #unsupported
]

{ #category : #staging }
TesseraLocalLogPort >> lookUp: someOids token: aToken [
	"#unsupported: TM1's one-replica log reaches no identity authority, so a staging that awaits a lookup ends as an unstaged dependency (TesseraHome requestLookups; §1.2 rule 5, 'An OID that no home holds')."
	^ #unsupported
]

{ #category : #proposing }
TesseraLocalLogPort >> propose: aType home: aHome payload: someBytes term: aTermOrNil whileWaiting: aBlock [
	"Propose to the one-replica log, which commits at once: no wake falls due while the entry waits, so aBlock is not used. TesseraLeadershipLost where another replica of the home, in a test, proposed in a later term than aTermOrNil."
	proposer := aHome.
	^ (log request: #propose:home:payload:term: withArguments: { aType. aHome. someBytes. aTermOrNil } asReadOnlyCopy) observation value
		ifNil: [ TesseraLeadershipLost new signal: 'another replica leads in a later term' ]
]

{ #category : #staging }
TesseraLocalLogPort >> rangeOf: anOid [
	"nil: TM1's one-replica log knows no static directory, and no record of another home's reservations (TESSERA v1.6, slice 5m)."
	^ nil
]

{ #category : #reservations }
TesseraLocalLogPort >> wantCertification: aRequest [
	"Nothing: TM1's one-replica log asks no identity authority (TM6's slice 6c), as for a further range (wantRange:); its home closes sessions on the certifications a caller presents."
	^ self
]

{ #category : #inspecting }
TesseraLocalLogPort >> wantDispatch: aRequest [
	"Nothing: TM1's one-replica log reaches no journal and no recipient (TM6's slice 6h), as it reaches no identity authority (wantCertification:); its home's items stay in the outbox, as in Phase 0a."
	^ self
]

{ #category : #outbox }
TesseraLocalLogPort >> reserveOutbox: someBytes quota: aQuota [
	"The local log carries one home, whose own outbox quota, checked as it evaluates, is below its group's (TM6's slice 6i): every reservation is granted."
	^ #reserved
]

{ #category : #outbox }
TesseraLocalLogPort >> reportOutbox: someBytes [
	"Nobody keeps a group's account on the local log."
	^ true
]

{ #category : #outbox }
TesseraLocalLogPort >> releaseOutbox [
	"Nobody keeps a group's account on the local log."
	^ true
]

{ #category : #ticks }
TesseraLocalLogPort >> noteWaitingEndedFor: aHome [
	"That aHome's leader stopped ticking is a simulated world's note for its run's log (TesseraWorldLogPort; TM6's slice 6n): nothing on the local log."
	^ nil
]

{ #category : #turns }
TesseraLocalLogPort >> yieldServing: aBoolean [
	"The home's turn that served its queue is over. Nobody here hands out turns, and none is wanted: a request to a home of one replica is served in the turn that brings it (TesseraHome alone:operation:), and the turn that its warden gives it (goOnAfterALostTurn) finds no queue."
]
