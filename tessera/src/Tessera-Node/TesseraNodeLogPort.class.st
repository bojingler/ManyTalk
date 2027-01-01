"I am a home replica's port to its node's voter when the node is a process of its own (the TESSERA session's TM3 design, slice 3c), an object of the home's actor. A question is put on the node loop's inbox (TesseraNodeLoop) with a reply cell, a SharedQueue the home's turn then waits on, as on a simulated group: propose:home:payload:term:whileWaiting: (answered { index. term } once committed, or #lost, which I signal as TesseraLeadershipLost; a wake of the ledger's schedule that falls due meanwhile comes on the same cell, { #wake. token }, and goes to the block, the turn waiting on, since a tick may be proposed while an entry of the home is unresolved, TM5's slice 5e5a), leaderTermFor: (the voter's term when it leads, else #notLeader), leaderHint (the node id of the leader the voter last heard of, or nil), committedIndex, entriesFrom: (the committed entries, verified, or #compacted when the voter's log dropped some of them with a compacted prefix), blocksOf:after: (the payloads of a home's allocation blocks in the voter's log after an index, committed or not, or #compacted: a new leader takes its block above them, TesseraHome ensureReady), and for full checkpoints (TM4's slice 4b) storeCheckpoint:home:cut:, holders and storedCheckpointOf: (the copy of a home the voter's store holds; a copy per home since TM5's slice 5a1). proposeTickFor:, a tick of the ledger of elapsed time that the voter appends as leader (§1.5), and proposeInclusion:, an inclusion record the voter appends as leader, are answered at once with the position the voter appended them at, or nil, nobody waiting for their commit, so that the home's next entry names the revision it will be applied at (TesseraHome nextRevision; TM5's slice 5e5a). Three go without a cell, and nobody waits for them: wakeAfter:token:, a wake the loop sends the home when it is due (TesseraHome wake:); compactThrough:, the voter's store dropping its log's prefix through an inclusion record's cut (TM4's slice 4b2); and wantRange:, a request for a further range of the home's reservations that the loop sends the identity authority's process, its answer sent to the home as rangeGranted: (TM4's slice 4f5). life is a shared cell the loop sets to 2 when it stops: a question to a loop that is gone is answered at once — TesseraCrash for a proposal or a checkpoint to store, the node being down; #notLeader, nil, 0 and no entries or blocks for the others; nothing for what goes without a cell — and a wait for an answer that will never come ends, never spinning on its cell (await:otherwise:). A node injects no faults: crashPoint: answers #continue (a harness kills the process instead). home is the ID of the home whose replica I serve, where the node runs several homes of its group (TM5's slice 5i1; nil for a node of one home, whose loop then takes every question as its one home's): a wake names it, so that the loop wakes that replica and puts a wake on that home's waiting proposal alone.

A reply cell is a SharedQueue for one process on each side, which needs no transaction: I make it for one question, the loop, one process, is the only one that answers on it, and the turn that asked is the only one that takes.

Turns and staging on a node (TM5's slice 5i2, T52): the home's replica takes its turns as on a simulated group (TesseraHome worldServe:, worldFetched:token:, worldObserved:token:, worldLookedUp:token:, worldWake:), and I answer the world's baton: yield and crashed do nothing, yieldServing: true asks the loop for the replica's next turn (#serve) while ready groups wait in its queue. reply:delivery: sends the answer to a delivery where the delivery says: on a server's reply cell (TesseraNodeServer hand:operation:to:from:), or to a stager's replica on this node, a supplier's bundle signed with the key of the node's machine, under its credential as a replica of the group ({ #stager. replica. token. credential. group }, as worldFetched:token:) and an observation answer carrying it ({ #observer. replica. token. credential }, as worldObserved:token:). A stager's fetch, its request for observations of publication and its lookup go on the loop's inbox without a cell (fetch:home:token:supplier:, observe:home:token:, lookUp:token:), and groupOf: asks the loop for the group of a home the node runs a replica of. On a node of one home, whose home is not named, the three answer #unsupported and groupOf: nil, as before: a staging there ends as an unstaged dependency."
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
	cell := SharedQueue new: 1 producers: #one consumers: #one.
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
	"Have the voter's store drop its log's prefix through aCut, an inclusion record's cut, as far as the verified copy of my home and those of the group's others cover it (§2.4, §5.1; TesseraFileStore compactThrough:home:by:); nobody waits. Nothing when the loop is gone."
	self isGone ifTrue: [ ^ self ].
	inbox nextPut: { #compactThrough. { aCut. home } asReadOnlyCopy. nil } asReadOnlyCopy
]

{ #category : #reading }
TesseraNodeLogPort >> blocksOf: aHome after: anIndex [
	"The payloads of aHome's allocation blocks in the voter's log after anIndex, committed or not, or #compacted (TesseraHome ensureReady: a new leader's block lies above them); none when the loop is gone."
	^ self ask: #blocksAfter with: { aHome. anIndex } otherwise: #()
]

{ #category : #reading }
TesseraNodeLogPort >> holdsEntryOf: aHome after: anIndex except: someTypes [
	"Whether the voter's log holds an entry of aHome after anIndex, committed or not, of a type that is not one of someTypes (TesseraHome holdsUndecidedWork); false when the loop is gone."
	^ self ask: #holdsEntry with: { aHome. anIndex. someTypes } otherwise: false
]

{ #category : #reservations }
TesseraNodeLogPort >> wantRange: aRequest [
	"Have the loop ask the identity authority's process for a further range of the home's reservations, aRequest { home. kind. number. allocation incarnation } (TesseraHome askForFurtherRanges; TM4's slice 4f5), its answer sent to the home as rangeGranted:; nobody waits for it. Nothing when the loop is gone."
	self isGone ifTrue: [ ^ self ].
	inbox nextPut: { #wantRange. { aRequest } asReadOnlyCopy. nil } asReadOnlyCopy
]

{ #category : #checkpoints }
TesseraNodeLogPort >> startOf: aHome [
	"The index after which every entry of aHome lies, where the voter's store holds no copy of it and none is missing, or nil."
	^ self ask: #startOf with: { aHome } otherwise: nil
]

{ #category : #checkpoints }
TesseraNodeLogPort >> storedCheckpointOf: aHome [
	"The content of aHome's checkpoint the voter's store holds, verified as it is read, or nil."
	^ self ask: #storedCheckpoint with: { aHome } otherwise: nil
]

{ #category : #sending }
TesseraNodeLogPort >> settled: aResult [
	"The home carried out an order, aResult { home. the order's digest. its result's bytes } (TesseraHome worldOrdered:): the loop brings it to the identity authority."
	self isGone ifTrue: [ ^ self ].
	inbox nextPut: { #settled. { aResult } asReadOnlyCopy. nil } asReadOnlyCopy
]

{ #category : #backups }
TesseraNodeLogPort >> wordOnBackup: someBytes [
	"{ what this node's machine says of the backup that someBytes describe, signed. the credential it is signed under } (TesseraNodeLoop wordOnBackup:); nil without an authority, or when the loop is gone."
	^ self ask: #wordOnBackup with: { someBytes } otherwise: nil
]

{ #category : #backups }
TesseraNodeLogPort >> registerBackup: someBytes [
	"#registered once the identity authority has registered the backup that someBytes describe, #unreachable, or why it refused, in words (TesseraNodeLoop registerBackup:reply:)."
	^ self ask: #registerBackup with: { someBytes } otherwise: #unreachable
]

{ #category : #staging }
TesseraNodeLogPort >> fetch: aFetch home: aHome token: aToken [
	"A probe's fetch (TesseraHome probeFor:; §1.2 rule 8), as fetch:home:token:supplier: sends the first turn of a stager's."
	^ self fetch: aFetch home: aHome token: aToken supplier: 0
]

{ #category : #staging }
TesseraNodeLogPort >> groupOf: aHome [
	"The number of the group the deployment places aHome in, which a supplier's role names ([1, group]), asked of the loop: the deployment's group for a home the node runs a replica of, nil for any other (TesseraNodeLoop groupOf:; TM5's slice 5i2), and nil on a node of one home."
	home isNil ifTrue: [ ^ nil ].
	^ self ask: #groupOf with: { aHome } otherwise: nil
]

{ #category : #staging }
TesseraNodeLogPort >> reading [
	"The process's monotonic timer in microseconds, which cannot be set or stepped (Appendix A, 'Elapsed-time evidence'), from which the leader measures how long a staging place is held (TesseraStaging holdReleasedAt:; TM5's slice 5d1)."
	^ SystemClock continuousMicros
]

{ #category : #staging }
TesseraNodeLogPort >> observe: aRequest home: aHome token: aToken [
	"A staging leader's request for observations of publication (a TesseraObservationRequest; §2.3; TM5's slice 5i2), put on the loop's inbox, which hands it to the node's own replica of aHome as a delivery (TesseraNodeLoop observe:): where that replica leads — its voter is this one, which leads every home of the group — it logs the observation and answers; its answer, with the node's machine credential, comes back to this replica as worldObserved:token: (reply:delivery:), and a replica that does not lead answers a redirect, which the request takes as no answer. #unsupported on a node of one home, and once the loop is gone."
	(home isNil or: [ self isGone ]) ifTrue: [ ^ #unsupported ].
	inbox nextPut: { #observe. { aRequest. aHome. aToken. home } asReadOnlyCopy. nil } asReadOnlyCopy.
	^ nil
]

{ #category : #staging }
TesseraNodeLogPort >> fetch: aFetch home: aHome token: aToken supplier: aTurn [
	"A stager's fetch { rootOid. limit. leastRevision } of a replica of aHome (§1.2 rule 5; TM5's slice 5i2, T52), put on the loop's inbox, which hands it to the node's own replica of aHome (TesseraNodeLoop fetch:); the answer, signed by the node's machine credential, comes back to this replica as worldFetched:token: (reply:delivery:). Every turn goes to that replica: in Phase 0's run across processes the homes of a deployment share one group, so the node's own replica is a replica of the group, and the one a node reaches; a turn after a lagging answer asks it again. #unsupported on a node of one home, whose replica's home is not named and which has no other home to stage from (TM3, TM4), and once the loop is gone."
	(home isNil or: [ self isGone ]) ifTrue: [ ^ #unsupported ].
	inbox nextPut: { #fetch. { aFetch asReadOnlyCopy. aHome. aToken. home } asReadOnlyCopy. nil } asReadOnlyCopy.
	^ nil
]

{ #category : #staging }
TesseraNodeLogPort >> lookUp: someOids token: aToken [
	"A staging leader's lookup at the identity authority (§1.2 rule 5, 'The lookup'; TM5's slice 5i2), put on the loop's inbox, which sends it on its connection to the authority's process, again on each new connection until it is answered (TesseraNodeLoop lookUp:); the authority's answer comes back to this replica as worldLookedUp:token:. #unsupported on a node of one home, and once the loop is gone."
	(home isNil or: [ self isGone ]) ifTrue: [ ^ #unsupported ].
	inbox nextPut: { #lookUp. { someOids asArray asReadOnlyCopy. aToken. home } asReadOnlyCopy. nil } asReadOnlyCopy.
	^ nil
]

{ #category : #private }
TesseraNodeLogPort >> await: aCell otherwise: aValue [
	"The next answer on aCell, a reply cell the loop answers on; aValue when the loop is gone, or goes before it answers. Outside a transaction the wait sleeps a millisecond between looks, so that a waiting turn spends no steps: the loop answers at its next pass, passMillis apart (TesseraNodeLoop passMillis), and a spin on Processor yield cost a test of real loops its step budget under two workers (2026-12-08). Inside one, where a timed wait is refused, it yields."
	| sleeps |
	sleeps := Transaction isActive not.
	[ aCell isEmpty ] whileTrue: [
		self isGone ifTrue: [ ^ aCell isEmpty ifTrue: [ aValue ] ifFalse: [ aCell next ] ].
		sleeps ifTrue: [ SystemClock sleepMillis: 1 ] ifFalse: [ Processor yield ] ].
	^ aCell next
]

{ #category : #proposing }
TesseraNodeLogPort >> propose: aType home: aHome payload: someBytes term: aTermOrNil whileWaiting: aBlock [
	"Propose to the voter and wait: { index. term } once committed; TesseraLeadershipLost when the voter left leadership first, or could not take the entry (#lost); TesseraLogExhausted when the voter's store has no room left for the entry's storage class (#exhausted, §2.4), nothing appended; TesseraCrash when the node's loop is gone, which ends the home's turn. While the entry waits, the loop may put a wake of the ledger's schedule on the reply cell, { #wake. token } (TesseraNodeLoop wakeWaitingProposal:, only while the cell is empty, so that the answer finds room): aBlock takes the token, since a tick may be proposed while an entry of the home is unresolved (§1.2; TM5's slice 5e5a), and the turn waits on."
	| cell var answer |
	self isGone ifTrue: [ ^ TesseraCrash new signal: 'node ' , node printString , ' is gone' ].
	cell := SharedQueue new: 2 producers: #one consumers: #one.
	inbox nextPut: { #propose. { aType. aHome. someBytes. aTermOrNil } asReadOnlyCopy. cell reference } asReadOnlyCopy.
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

{ #category : #private }
TesseraNodeLogPort >> send: aSelector to: aReplica with: someArguments [
	"Send aReplica, another home's actor on this node, aSelector without waiting; a full mailbox or a replica gone loses it, as a network loses a message, and the stager's deadline bounds the wait."
	^ [ aReplica send: aSelector withArguments: someArguments asReadOnlyCopy ]
		on: Error
		do: [ :e | e return: nil ]
]

{ #category : #serving }
TesseraNodeLogPort >> yieldServing: aBoolean [
	"The home's turn that served its queue is over (TesseraHome worldServe:, as on a simulated group; TM5's slice 5i2): where groups still wait ready, the loop is asked to give the replica another turn (worldServe: with no delivery), so that its queue is served one entry a turn, between the loop's other messages to it."
	(aBoolean and: [ self isGone not ]) ifTrue: [ inbox nextPut: { #serve. { home } asReadOnlyCopy. nil } asReadOnlyCopy ]
]

{ #category : #serving }
TesseraNodeLogPort >> yield [
	"The end of a turn a simulated world would take the baton back from (TesseraHome worldApplyThrough:, worldLed, worldWake:): nothing on a node, whose replicas take their turns as their messages come."
	^ nil
]

{ #category : #serving }
TesseraNodeLogPort >> crashed [
	"A turn ended by a crash point (TesseraCrash): nothing more on a node, whose loop is gone or going; a server's task waiting on a reply cell gives up at its bound (TesseraNodeServer)."
	^ nil
]

{ #category : #serving }
TesseraNodeLogPort >> reply: aResponse delivery: aDelivery [
	"The response to a delivery the home answers in a later turn than the one it arrived in (TesseraHome answer:with:; TM5's slice 5i2), sent where the delivery says: to a stager's replica as a supplier's answer to its fetch, { #stager. replica. token. supplier }, a bundle with objects signed on the way by the node's machine as a replica of the group (the statement of staged objects and facts, edition 18 R9.3 type 14), supplier being { signed credential. group. suite. key name } (TesseraNodeLoop supplier), as a node signs what its replicas supply (worldFetched:token:); to a stager's replica as the answer to its request for observations of publication, { #observer. replica. token. credential }, an observation answer carrying the credential (worldObserved:token:); and otherwise on the reply cell the delivery names, a reference to a SharedQueue a server looks at (TesseraNodeServer)."
	(aDelivery isArray and: [ aDelivery notEmpty and: [ aDelivery first = #stager ] ]) ifTrue: [
		^ self
			send: #worldFetched:token:
			to: (aDelivery at: 2)
			with: { ((aResponse isKindOf: TesseraBundle) and: [ aResponse hasObjects ])
					ifTrue: [ self signed: aResponse as: (aDelivery at: 4) ]
					ifFalse: [ aResponse ].
				aDelivery at: 3 } ].
	(aDelivery isArray and: [ aDelivery notEmpty and: [ aDelivery first = #observer ] ]) ifTrue: [
		^ self
			send: #worldObserved:token:
			to: (aDelivery at: 2)
			with: { (aResponse isKindOf: TesseraObservationAnswer)
					ifTrue: [ aResponse withCredential: (aDelivery at: 4) ]
					ifFalse: [ aResponse ].
				aDelivery at: 3 } ].
	(aDelivery isNil or: [ aDelivery isSymbol ]) ifTrue: [ ^ self ].
	(SharedQueue on: aDelivery) nextPut: aResponse
]

{ #category : #staging }
TesseraNodeLogPort >> rangeOf: anOid [
	"The record { home. low. high } of the first reservation of a home of the deployment that holds anOid, asked of the loop (TesseraNodeLoop rangeOf:; TESSERA v1.6, slice 5m), or nil; nil on a node of one home, which stages nothing."
	home isNil ifTrue: [ ^ nil ].
	^ self ask: #rangeOf with: { anOid } otherwise: nil
]

{ #category : #inspecting }
TesseraNodeLogPort >> wantCertification: aRequest [
	"Have the loop ask the identity authority's process for the runs of sessions closed there, aRequest { home. low. limit. token } (TesseraHome askForCertificationIfDue; TM6's slice 6c), its answer sent to the home as worldCertified: { token. statements. more } (TM6's slice 6k2), as wantRange: asks for a range."
	self isGone ifTrue: [ ^ self ].
	inbox nextPut: { #wantCertification. { aRequest } asReadOnlyCopy. nil } asReadOnlyCopy
]

{ #category : #inspecting }
TesseraNodeLogPort >> wantDispatch: aRequest [
	"Have the loop carry a home's call to the non-production journal's process, aRequest { home. target. operation. arguments. token. attempt } (TesseraHome ask:of:with:ids:attempt:; TM6's slice 6k2), its answer sent to the home as worldDispatched: { token. answer }, as wantCertification: asks the authority. A loop given no journal's port answers #(#unavailable) at once (TesseraNodeLoop wantDispatch:)."
	self isGone ifTrue: [ ^ self ].
	inbox nextPut: { #wantDispatch. { aRequest } asReadOnlyCopy. nil } asReadOnlyCopy
]

{ #category : #outbox }
TesseraNodeLogPort >> reserveOutbox: someBytes quota: aQuota [
	"Reserve the charge of my home's effectful transition within its group's outbox quota aQuota at the voter, as leader, before it is proposed (TesseraRaftNode reserveOutbox:home:quota:; §2.4 L1033; TM6's slice 6i): #reserved, #full, or #notLeader, also when the loop is gone."
	^ self ask: #reserveOutbox with: { someBytes. home. aQuota } otherwise: #notLeader
]

{ #category : #outbox }
TesseraNodeLogPort >> reportOutbox: someBytes [
	"My home's replica has applied outbox items of someBytes in all, which the voter's account takes (TesseraRaftNode reportOutbox:home:). Answered once taken."
	^ self ask: #reportOutbox with: { someBytes. home } otherwise: true
]

{ #category : #outbox }
TesseraNodeLogPort >> releaseOutbox [
	"My home's reserved transition is resolved: the voter's account drops its reservation (TesseraRaftNode releaseOutbox:)."
	^ self ask: #releaseOutbox with: { home } otherwise: true
]

{ #category : #ticks }
TesseraNodeLogPort >> noteWaitingEndedFor: aHome [
	"That aHome's leader stopped ticking is a simulated world's note for its run's log (TesseraWorldLogPort; TM6's slice 6n): nothing on a node."
	^ nil
]

{ #category : #serving }
TesseraNodeLogPort >> signed: aBundle as: aSupplier [
	"aBundle signed by the node's machine, aSupplier being { signed credential. group. suite. key name }. Where the machine has changed its key since the delivery came and destroyed that pair (§6.5.3, 'Key rotation' 6; TM7's slice 7h), aBundle as it is: the stager refuses an answer without its statement, as it would refuse one under a credential that the floor revokes, and asks again."
	^ [ aBundle
			signedBy: (TesseraCredential fromSigned: aSupplier first)
			group: (aSupplier at: 2)
			suite: (aSupplier at: 3)
			key: (aSupplier at: 4) ]
		on: TesseraTrustUnavailable
		do: [ :e | e return: aBundle ]
]
