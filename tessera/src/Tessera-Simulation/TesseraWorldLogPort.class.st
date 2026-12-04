"I am a home replica's port to its voter in a simulated world (the TESSERA session's TM2 world design), an object of the home's actor. A question to the voter is a message to the world with a reply cell, a SharedQueue the home then waits on: propose:home:payload: (the home yields the baton while its entry waits; answered { index. term } once committed, or #lost, which I signal as TesseraLeadershipLost), leaderTermFor: (the voter's term when it leads, else #notLeader), leaderHint, committedIndex, entriesFrom: (the committed entries, verified, or #compacted when the voter's log dropped some of them with a compacted prefix), blocksOf:after: (the payloads of a home's allocation blocks in the voter's log after an index, committed or not, or #compacted: a new leader takes its block above them, TesseraHome ensureReady), and for full checkpoints (TM4's slice 4b) storeCheckpoint:home:cut:, holders and storedCheckpointOf: (the copy of a home the voter's store holds; a copy per home since TM5's slice 5a1). reply:delivery:, yield and crashed tell the world without waiting, and so do the ledger's proposeTickFor: and wakeAfter:token: (§1.5), proposeInclusion: and compactThrough: (the voter's store drops its log's prefix through an inclusion record's cut, TM4's slice 4b2), and wantRange:, a request for a further range of the home's reservations that the world carries to the identity authority, its answer coming back as worldRangeGranted: (TM4's slice 4f5). Crash points are armed in me (arm:) and checked here (crashPoint:), so that the home asks nothing of the world from inside a transaction, where an actor's send is refused."
Class {
	#name : #TesseraWorldLogPort,
	#superclass : #IdentityObject,
	#instVars : [ 'world', 'node', 'incarnation', 'armed' ],
	#category : 'Tessera-Simulation'
}

{ #category : #'instance creation' }
TesseraWorldLogPort class >> world: aWorld node: aNode incarnation: anIncarnation [
	^ self new setWorld: aWorld node: aNode incarnation: anIncarnation
]

{ #category : #faults }
TesseraWorldLogPort >> arm: aName [
	armed add: aName.
	^ aName
]

{ #category : #private }
TesseraWorldLogPort >> ask: aSelector with: someArguments [
	"Send to the world with a reply cell and wait for the answer."
	| queue |
	queue := SharedQueue new: 1.
	world send: aSelector withArguments: (someArguments , { queue reference }) asReadOnlyCopy.
	^ queue next
]

{ #category : #reading }
TesseraWorldLogPort >> committedIndex [
	^ self ask: #committedIndexOf:incarnation:replyTo: with: { node. incarnation }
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
	world send: #crashedFrom:incarnation: withArguments: { node. incarnation } asReadOnlyCopy
]

{ #category : #reading }
TesseraWorldLogPort >> entriesFrom: anIndex [
	^ self ask: #entriesFrom:node:incarnation:replyTo: with: { anIndex. node. incarnation }
]

{ #category : #terms }
TesseraWorldLogPort >> leaderHint [
	^ self ask: #leaderHintOf:replyTo: with: { node }
]

{ #category : #terms }
TesseraWorldLogPort >> leaderTermFor: aTermOrNil [
	"The voter's term when it leads, #notLeader otherwise; the home's own term plays no part."
	^ self ask: #leaderTermOf:incarnation:replyTo: with: { node. incarnation }
]

{ #category : #proposing }
TesseraWorldLogPort >> propose: aType home: aHome payload: someBytes [
	"Propose to the voter through the world and wait: { index. term } once committed; TesseraLeadershipLost when the voter left leadership first (#lost); TesseraLogExhausted when the voter's store has no room left for the entry's storage class (#exhausted, §2.4), nothing appended; TesseraCrash when this replica's incarnation is gone (#crashed), which ends its turn."
	| answer |
	answer := self ask: #propose:home:payload:node:incarnation:replyTo: with: { aType. aHome. someBytes. node. incarnation }.
	answer = #lost ifTrue: [ ^ TesseraLeadershipLost new signal: 'node ' , node printString , ' left leadership before its entry committed' ].
	answer = #exhausted ifTrue: [ ^ TesseraLogExhausted new signal: (TesseraProfile storageClassOf: aType) ].
	answer = #crashed ifTrue: [ ^ TesseraCrash new signal: 'node ' , node printString , ' is gone' ].
	^ answer
]

{ #category : #world }
TesseraWorldLogPort >> reply: aResponse delivery: anId [
	world send: #reply:delivery:node:incarnation: withArguments: { aResponse. anId. node. incarnation } asReadOnlyCopy
]

{ #category : #initialization }
TesseraWorldLogPort >> setWorld: aWorld node: aNode incarnation: anIncarnation [
	world := aWorld.
	node := aNode.
	incarnation := anIncarnation.
	armed := Set new
]

{ #category : #world }
TesseraWorldLogPort >> yield [
	world send: #yieldFrom:incarnation: withArguments: { node. incarnation } asReadOnlyCopy
]

{ #category : #world }
TesseraWorldLogPort >> yieldServing: aBoolean [
	"The home's turn that served its queue is over: the baton goes back, saying whether groups still wait in its queue."
	world send: #yieldFrom:incarnation:more: withArguments: { node. incarnation. aBoolean } asReadOnlyCopy
]

{ #category : #ticks }
TesseraWorldLogPort >> proposeTickFor: aHome [
	"Have the voter, as leader, append a tick of aHome's ledger (§1.5), taking its commit index and then its timer's reading as it does; nobody waits for its commit, which the replica applies as it applies every entry."
	world send: #proposeTick:node:incarnation: withArguments: { aHome. node. incarnation } asReadOnlyCopy
]

{ #category : #ticks }
TesseraWorldLogPort >> wakeAfter: someMicros token: aToken [
	"Have the home's actor woken after someMicros microseconds of simulated time (whole ticks of a millisecond, rounded up) with aToken (TesseraHome worldWake:)."
	world send: #wake:incarnation:after:token: withArguments: { node. incarnation. (someMicros + 999) // 1000. aToken } asReadOnlyCopy
]

{ #category : #checkpoints }
TesseraWorldLogPort >> storeCheckpoint: someBytes home: aHome cut: anIndex [
	"Have the voter's store keep the home's checkpoint content as of cut anIndex: the manifest { home. cut. C } once verified, #refused when the store refuses it; TesseraCrash when this replica's incarnation is gone."
	| answer |
	answer := self ask: #storeCheckpoint:home:cut:node:incarnation:replyTo: with: { someBytes. aHome. anIndex. node. incarnation }.
	answer = #crashed ifTrue: [ ^ TesseraCrash new signal: 'node ' , node printString , ' is gone' ].
	^ answer
]

{ #category : #checkpoints }
TesseraWorldLogPort >> holders [
	"{ node. copy } of every voter whose verified checkpoint the voter knows of, as leader (TesseraRaftNode holders)."
	^ self ask: #holdersOf:incarnation:replyTo: with: { node. incarnation }
]

{ #category : #checkpoints }
TesseraWorldLogPort >> proposeInclusion: someFields [
	"Have the voter, as leader, append an inclusion record (INC) for someFields { home. cut. C. holders }, taking its commit index and then its timer's reading as it does (the record carries a tick, §1.5); nobody waits for its commit."
	world send: #proposeInclusion:node:incarnation: withArguments: { someFields asReadOnlyCopy. node. incarnation } asReadOnlyCopy
]

{ #category : #checkpoints }
TesseraWorldLogPort >> compactThrough: aCut [
	"Have the voter's store drop its log's prefix through aCut, an inclusion record's cut, as far as its own verified copy covers it (§2.4, §5.1); nobody waits."
	world send: #compactThrough:node:incarnation: withArguments: { aCut. node. incarnation } asReadOnlyCopy
]

{ #category : #reading }
TesseraWorldLogPort >> blocksOf: aHome after: anIndex [
	"The payloads of aHome's allocation blocks in the voter's log after anIndex, committed or not, or #compacted (TesseraHome ensureReady: a new leader's block lies above them)."
	^ self ask: #blocksOf:after:node:incarnation:replyTo: with: { aHome. anIndex. node. incarnation }
]

{ #category : #reservations }
TesseraWorldLogPort >> wantRange: aRequest [
	"Have the world ask the identity authority for a further range of the home's reservations, aRequest { home. kind. number } (TesseraHome askForFurtherRanges; TM4's slice 4f5), its answer delivered to this replica as worldRangeGranted:; nobody waits for it."
	world send: #wantRange:node:incarnation: withArguments: { aRequest. node. incarnation } asReadOnlyCopy
]

{ #category : #checkpoints }
TesseraWorldLogPort >> storedCheckpointOf: aHome [
	"The content of aHome's checkpoint the voter's store holds, verified as it is read, or nil."
	^ self ask: #storedCheckpointOf:home:incarnation:replyTo: with: { node. aHome. incarnation }
]
