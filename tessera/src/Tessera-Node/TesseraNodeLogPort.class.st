"I am a home replica's port to its node's voter when the node is a process of its own (the TESSERA session's TM3 design, slice 3c), an object of the home's actor. A question is put on the node loop's inbox (TesseraNodeLoop) with a reply cell, a SharedQueue the home's turn then waits on, as on a simulated group: propose:home:payload:whileWaiting: (answered { index. term } once committed, or #lost, which I signal as TesseraLeadershipLost; a wake of the ledger's schedule that falls due meanwhile comes on the same cell, { #wake. token }, and goes to the block, the turn waiting on, since a tick may be proposed while an entry of the home is unresolved, TM5's slice 5e5a), leaderTermFor: (the voter's term when it leads, else #notLeader), leaderHint (the node id of the leader the voter last heard of, or nil), committedIndex, entriesFrom: (the committed entries, verified, or #compacted when the voter's log dropped some of them with a compacted prefix), blocksOf:after: (the payloads of a home's allocation blocks in the voter's log after an index, committed or not, or #compacted: a new leader takes its block above them, TesseraHome ensureReady), and for full checkpoints (TM4's slice 4b) storeCheckpoint:home:cut:, holders and storedCheckpointOf: (the copy of a home the voter's store holds; a copy per home since TM5's slice 5a1). proposeTickFor:, a tick of the ledger of elapsed time that the voter appends as leader (§1.5), and proposeInclusion:, an inclusion record the voter appends as leader, are answered at once with the position the voter appended them at, or nil, nobody waiting for their commit, so that the home's next entry names the revision it will be applied at (TesseraHome nextRevision; TM5's slice 5e5a). Three go without a cell, and nobody waits for them: wakeAfter:token:, a wake the loop sends the home when it is due (TesseraHome wake:); compactThrough:, the voter's store dropping its log's prefix through an inclusion record's cut (TM4's slice 4b2); and wantRange:, a request for a further range of the home's reservations that the loop sends the identity authority's process, its answer sent to the home as rangeGranted: (TM4's slice 4f5). life is a shared cell the loop sets to 2 when it stops: a question to a loop that is gone is answered at once — TesseraCrash for a proposal or a checkpoint to store, the node being down; #notLeader, nil, 0 and no entries or blocks for the others; nothing for what goes without a cell — and a wait for an answer that will never come ends, never spinning on its cell (await:otherwise:). A node injects no faults: crashPoint: answers #continue (a harness kills the process instead). home is the ID of the home whose replica I serve, where the node runs several homes of its group (TM5's slice 5i1; nil for a node of one home, whose loop then takes every question as its one home's): a wake names it, so that the loop wakes that replica and puts a wake on that home's waiting proposal alone."
Class {
	#name : #TesseraNodeLogPort,
	#superclass : #IdentityObject,
	#instVars : [ 'node', 'inbox', 'life', 'home' ],
	#category : 'Tessera-Node'
}

{ #category : #'instance creation' }
TesseraNodeLogPort class >> node: anId inbox: anInboxReference life: aLifeReference [
	^ self new setNode: anId inbox: anInboxReference life: aLifeReference
]

{ #category : #faults }
TesseraNodeLogPort >> arm: aName [
	"A node injects no faults: nothing to arm."
	^ aName
]

{ #category : #private }
TesseraNodeLogPort >> ask: aSelector with: someArguments otherwise: aValue [
	"Put the question on the loop's inbox with a reply cell and wait for the answer; aValue when the loop is gone, or goes before it answers (await:otherwise:)."
	| cell |
	self isGone ifTrue: [ ^ aValue ].
	cell := SharedQueue new: 1.
	inbox nextPut: { aSelector. someArguments asReadOnlyCopy. cell reference } asReadOnlyCopy.
	^ self await: cell otherwise: aValue
]

{ #category : #reading }
TesseraNodeLogPort >> committedIndex [
	^ self ask: #committedIndex with: #() otherwise: 0
]

{ #category : #faults }
TesseraNodeLogPort >> crashPoint: aName [
	"A node injects no faults."
	^ #continue
]

{ #category : #reading }
TesseraNodeLogPort >> entriesFrom: anIndex [
	"The committed entries from anIndex, each verified as the voter read it."
	^ self ask: #entriesFrom with: { anIndex } otherwise: #()
]

{ #category : #private }
TesseraNodeLogPort >> isGone [
	"Whether the node's loop has stopped."
	^ (life at: 1) = 2
]

{ #category : #terms }
TesseraNodeLogPort >> leaderHint [
	"The node id of the leader the voter last heard of in its term, or nil."
	^ self ask: #leaderHint with: #() otherwise: nil
]

{ #category : #terms }
TesseraNodeLogPort >> leaderTermFor: aTermOrNil [
	"The voter's term when it leads, #notLeader otherwise; the home's own term plays no part."
	^ self ask: #leaderTerm with: #() otherwise: #notLeader
]

{ #category : #initialization }
TesseraNodeLogPort >> setNode: anId inbox: anInboxReference life: aLifeReference [
	node := anId.
	inbox := SharedQueue on: anInboxReference.
	life := aLifeReference
]

{ #category : #ticks }
TesseraNodeLogPort >> proposeTickFor: aHome [
	"Have the voter, as leader, append a tick of aHome's ledger (§1.5), taking its commit index and then the loop's clock as it does (TesseraNodeLoop proposeTick:into:); answers the tick's position { index. term }, or nil where nothing was appended or the loop is gone. Nobody waits for its commit."
	^ self ask: #tick with: { aHome } otherwise: nil
]

{ #category : #ticks }
TesseraNodeLogPort >> wakeAfter: someMicros token: aToken [
	"Have the home's actor woken after someMicros microseconds with aToken (TesseraHome wake:, sent by the loop), naming my home (TM5's slice 5i1). Nothing when the loop is gone."
	self isGone ifTrue: [ ^ self ].
	inbox nextPut: { #wake. { someMicros. aToken. home } asReadOnlyCopy. nil } asReadOnlyCopy
]

{ #category : #checkpoints }
TesseraNodeLogPort >> storeCheckpoint: someBytes home: aHome cut: anIndex [
	"Have the voter's store keep the home's checkpoint content as of cut anIndex: the manifest { home. cut. C } once verified, #refused when the store refuses it; TesseraCrash when the node's loop is gone."
	| answer |
	answer := self ask: #storeCheckpoint with: { someBytes. aHome. anIndex } otherwise: #crashed.
	answer = #crashed ifTrue: [ ^ TesseraCrash new signal: 'node ' , node printString , ' is gone' ].
	^ answer
]

{ #category : #checkpoints }
TesseraNodeLogPort >> holders [
	"{ node. copy } of every voter whose verified checkpoint the voter knows of, as leader."
	^ self ask: #holders with: #() otherwise: #()
]

{ #category : #checkpoints }
TesseraNodeLogPort >> proposeInclusion: someFields [
	"Have the voter, as leader, append an inclusion record (INC) for someFields { home. cut. C. holders }, taking its commit index and then the loop's clock as it does; answers its position { index. term }, or nil where nothing was appended or the loop is gone. Nobody waits for its commit."
	^ self ask: #inclusion with: { someFields asReadOnlyCopy } otherwise: nil
]

{ #category : #checkpoints }
TesseraNodeLogPort >> compactThrough: aCut [
	"Have the voter's store drop its log's prefix through aCut, an inclusion record's cut, as far as its own verified copy covers it (§2.4, §5.1; TesseraFileStore compactThrough:by:); nobody waits. Nothing when the loop is gone."
	self isGone ifTrue: [ ^ self ].
	inbox nextPut: { #compactThrough. { aCut } asReadOnlyCopy. nil } asReadOnlyCopy
]

{ #category : #reading }
TesseraNodeLogPort >> blocksOf: aHome after: anIndex [
	"The payloads of aHome's allocation blocks in the voter's log after anIndex, committed or not, or #compacted (TesseraHome ensureReady: a new leader's block lies above them); none when the loop is gone."
	^ self ask: #blocksAfter with: { aHome. anIndex } otherwise: #()
]

{ #category : #reservations }
TesseraNodeLogPort >> wantRange: aRequest [
	"Have the loop ask the identity authority's process for a further range of the home's reservations, aRequest { home. kind. number } (TesseraHome askForFurtherRanges; TM4's slice 4f5), its answer sent to the home as rangeGranted:; nobody waits for it. Nothing when the loop is gone."
	self isGone ifTrue: [ ^ self ].
	inbox nextPut: { #wantRange. { aRequest } asReadOnlyCopy. nil } asReadOnlyCopy
]

{ #category : #checkpoints }
TesseraNodeLogPort >> storedCheckpointOf: aHome [
	"The content of aHome's checkpoint the voter's store holds, verified as it is read, or nil."
	^ self ask: #storedCheckpoint with: { aHome } otherwise: nil
]

{ #category : #staging }
TesseraNodeLogPort >> fetch: aFetch home: aHome token: aToken [
	"#unsupported: a node's process carries no fetch to another home's replica before TM5's slice that takes staging across processes (T52), so a staging that needs one ends as an unstaged dependency (TesseraHome fetchNextFor:; §1.2 rule 3)."
	^ #unsupported
]

{ #category : #staging }
TesseraNodeLogPort >> groupOf: aHome [
	"nil until staging crosses processes (T52)."
	^ nil
]

{ #category : #staging }
TesseraNodeLogPort >> reading [
	"The process's monotonic timer in microseconds, which cannot be set or stepped (Appendix A, 'Elapsed-time evidence'), from which the leader measures how long a staging place is held (TesseraStaging holdReleasedAt:; TM5's slice 5d1)."
	^ SystemClock continuousMicros
]

{ #category : #staging }
TesseraNodeLogPort >> observe: aRequest home: aHome token: aToken [
	"#unsupported: a node's process carries no request for observations of publication to another home's leader before TM5's slice that takes staging across processes (T52), so a staging that awaits one ends as an unstaged dependency (TesseraHome requestObservationsOf:; §2.3)."
	^ #unsupported
]

{ #category : #staging }
TesseraNodeLogPort >> fetch: aFetch home: aHome token: aToken supplier: aTurn [
	"#unsupported, as fetch:home:token: answers: a node's process carries no fetch to another home's replica before staging across processes (T52), and so none to another supplier of one (TM5's slice 5e2b)."
	^ #unsupported
]

{ #category : #staging }
TesseraNodeLogPort >> lookUp: someOids token: aToken [
	"#unsupported: a node's process carries no lookup to the identity authority before TM5's slice that takes staging across processes (T52), so a staging that awaits one ends as an unstaged dependency (TesseraHome requestLookups; §1.2 rule 5, 'An OID that no home holds')."
	^ #unsupported
]

{ #category : #private }
TesseraNodeLogPort >> await: aCell otherwise: aValue [
	"The next answer on aCell, a reply cell the loop answers on; aValue when the loop is gone, or goes before it answers."
	[ aCell isEmpty ] whileTrue: [
		self isGone ifTrue: [ ^ aCell isEmpty ifTrue: [ aValue ] ifFalse: [ aCell next ] ].
		Processor yield ].
	^ aCell next
]

{ #category : #proposing }
TesseraNodeLogPort >> propose: aType home: aHome payload: someBytes whileWaiting: aBlock [
	"Propose to the voter and wait: { index. term } once committed; TesseraLeadershipLost when the voter left leadership first, or could not take the entry (#lost); TesseraLogExhausted when the voter's store has no room left for the entry's storage class (#exhausted, §2.4), nothing appended; TesseraCrash when the node's loop is gone, which ends the home's turn. While the entry waits, the loop may put a wake of the ledger's schedule on the reply cell, { #wake. token } (TesseraNodeLoop wakeWaitingProposal:, only while the cell is empty, so that the answer finds room): aBlock takes the token, since a tick may be proposed while an entry of the home is unresolved (§1.2; TM5's slice 5e5a), and the turn waits on."
	| cell var answer |
	self isGone ifTrue: [ ^ TesseraCrash new signal: 'node ' , node printString , ' is gone' ].
	cell := SharedQueue new: 2.
	inbox nextPut: { #propose. { aType. aHome. someBytes } asReadOnlyCopy. cell reference } asReadOnlyCopy.
	answer := self await: cell otherwise: #crashed.
	[ (answer isKindOf: Symbol) not and: [ answer first = #wake ] ] whileTrue: [
		aBlock value: answer last.
		answer := self await: cell otherwise: #crashed ].
	answer = #lost ifTrue: [ ^ TesseraLeadershipLost new signal: 'node ' , node printString , ' left leadership before its entry committed' ].
	answer = #exhausted ifTrue: [ ^ TesseraLogExhausted new signal: (TesseraProfile storageClassOf: aType) ].
	answer = #crashed ifTrue: [ ^ TesseraCrash new signal: 'node ' , node printString , ' is gone' ].
	^ answer
]

{ #category : #'instance creation' }
TesseraNodeLogPort class >> node: anId home: aHome inbox: anInboxReference life: aLifeReference [
	"The port of the replica of aHome on node anId (TM5's slice 5i1)."
	^ self new setNode: anId inbox: anInboxReference life: aLifeReference; setHome: aHome; yourself
]

{ #category : #initialization }
TesseraNodeLogPort >> setHome: aHome [
	home := aHome
]
