"I serve the homes of one node to their callers (milestone TM3's first slice; one server for several homes since TM5's slice 5i1; over channels since TM7's slice 7d). I run in the process that serves, in a Task of my own beside the node's loop, with the connections of the node's machine (TesseraConnections), and I am a loop as the node's is: whoever runs me calls pass after pass (TesseraNodeLoop run:). Each pass begins with the block that my owner gave me (eachPass:; TM7's slice 7g), which takes over what the machine trusts by now.

Who connects proves that it is a caller (TesseraWireRoles admitsAtNode:group:), and a delivery carries a key of that caller or is refused (refusalOfDelivery:over:; §1.4, 'The session's caller, and no other'). Each delivery is one frame in and its answer one frame out (TesseraWire). hello answers the facts from which a caller builds its keys and bindings, { timeline. homeId. rootOid }; submit:, lookUp: and query:references: go to the home's replica, and its response goes back. entriesFrom:, the group's committed log, is the evidence of a harness's checker (decision T27) and shows every caller's requests: I refuse it unless I was told to give it (givesEvidence:). A session is asked of the identity authority, never of me. A frame that cannot be read ends its channel; a delivery the wire does not know, one the peer may not make, and one the home fails on are answered with a refusal, and serving goes on.

homes holds { replica. facts } for each home, in the order they opened; a delivery goes to the home it names (TesseraWire delivery:toHome:), or to the first where it names none. The replicas are a node loop's, which takes their turns as a simulated world does: a request, a status lookup and a strict query without references go into the home's queue with a reference to a reply cell (TesseraHome worldServe:; TM5's slice 5i2), answered by the turn they arrive in or by one after a staging of their declared dependencies; the others are requests of the replica's actor, a query with references staging nothing. I never wait for a home, whose turn may wait for the group: what a delivery waits for is kept beside its channel (waiting) and looked at in each pass, and other callers are served meanwhile. A channel has one delivery at a time; what it sends after it is read once that is answered (TesseraChannelLink pause). No answer within answerMillis is answered with a refusal.

A channel on which nothing was asked for idleMillis is closed.

The reply cell of a delivery is a SharedQueue for one process on each side, which needs no transaction: I make it for one delivery, the home that gets it answers on it in its turns, which come one after the other, and I alone take."
Class {
	#name : #TesseraNodeServer,
	#superclass : #IdentityObject,
	#instVars : [ 'homes', 'group', 'connections', 'port', 'waiting', 'heard', 'sweptAt', 'answerMillis', 'idleMillis', 'givesEvidence', 'stopWhen', 'stopped', 'eachPass' ],
	#category : 'Tessera-Net'
}

{ #category : #bounds }
TesseraNodeServer class >> answerMillis [
	"How long a home's answer is waited for before the caller hears a refusal: 50 s, below a caller's own wait (TesseraNodeClient answerMillis, 60 s), so that the caller hears the refusal rather than giving up on its channel."
	^ 50000
]

{ #category : #'instance creation' }
TesseraNodeServer class >> homes: someHomes group: aGroupNumber connections: someConnections [
	"The server of someHomes, { replica (an actor's reference). facts } each in the order they opened, facts being { timeline. homeId. rootOid }, rootOid nil where the replica is to tell it (factsOf:from:), over someConnections, whose machine is certified as a replica of the group aGroupNumber; not yet listening."
	^ self new setHomes: someHomes group: aGroupNumber connections: someConnections
]

{ #category : #bounds }
TesseraNodeServer class >> idleMillis [
	"How long a channel may wait for its next delivery before it is closed."
	^ 600000
]

{ #category : #deliveries }
TesseraNodeServer >> answer: aDelivery from: aLink [
	"The answer's bytes to a delivery the wire read, { selector. its arguments } and the home it names, if any; nil for one whose answer the home gives later (await:thenAnswer:from:)."
	| selector arguments served refusal |
	refusal := TesseraWireRoles refusalOfDelivery: aDelivery over: aLink channel.
	refusal isNil ifFalse: [ ^ TesseraWire errorBytes: refusal ].
	selector := aDelivery first.
	arguments := aDelivery at: 2.
	served := self servedFor: (aDelivery size > 2 ifTrue: [ aDelivery at: 3 ] ifFalse: [ nil ]).
	served isNil ifTrue: [ ^ TesseraWire errorBytes: 'no replica of home ' , (aDelivery at: 3) printString , ' on this node' ].
	selector = #hello ifTrue: [ ^ self factsOf: served from: aLink ].
	selector = #entriesFrom: ifTrue: [
		givesEvidence ifFalse: [ ^ TesseraWire errorBytes: 'this node gives no evidence' ].
		^ self request: #committedEntriesFrom: with: arguments of: served first thenAnswer: [ :entries | TesseraWire entriesBytes: entries ] from: aLink ].
	(#(#submit: #lookUp:) includes: selector) ifTrue: [ ^ self hand: arguments first operation: selector to: served first from: aLink ].
	(arguments at: 2) isEmpty ifTrue: [ ^ self hand: arguments first operation: #query: to: served first from: aLink ].
	^ self request: selector with: arguments of: served first thenAnswer: [ :response | TesseraWire responseBytes: response ] from: aLink
]

{ #category : #initialization }
TesseraNodeServer >> answerMillis: anAnswerBound idleMillis: anIdleBound [
	"Other bounds than my class's (tests)."
	answerMillis := anAnswerBound.
	idleMillis := anIdleBound
]

{ #category : #running }
TesseraNodeServer >> connections [
	"The connections of my process, for which TesseraNodeLoop run: rests between passes."
	^ connections
]

{ #category : #deliveries }
TesseraNodeServer >> deliver: aPayload from: aLink [
	"Take one delivery, and answer it on aLink now or, where the home answers it in a later turn, then."
	| delivery answer |
	heard at: aLink put: self now.
	delivery := [ TesseraWire deliveryFrom: aPayload ] on: Error do: [ :e | e return: nil ].
	answer := delivery isNil
		ifTrue: [ TesseraWire errorBytes: 'a delivery the wire does not know' ]
		ifFalse: [ self answering: [ self answer: delivery from: aLink ] ].
	answer isNil ifFalse: [ connections write: answer to: aLink ]
]

{ #category : #deliveries }
TesseraNodeServer >> giveAnswers [
	"Send the answers that the homes gave since the last pass, and a refusal for each delivery that has waited answerMillis; the channel of each is read again. An answer whose channel is gone is dropped: its caller asks again under the same key (§1.4)."
	| now |
	waiting isEmpty ifTrue: [ ^ self ].
	now := self now.
	waiting asArray do: [ :each | | link given |
		link := each first.
		given := (each at: 2) value.
		(link isClosed or: [ given or: [ now > (each at: 4) ] ]) ifTrue: [
			waiting remove: each.
			link isClosed ifFalse: [
				heard at: link put: now.
				link resume.
				connections
					write: (given
						ifTrue: [ self answering: (each at: 3) ]
						ifFalse: [ TesseraWire errorBytes: 'no answer from the home within ' , answerMillis printString , ' ms' ])
					to: link ] ] ]
]

{ #category : #initialization }
TesseraNodeServer >> givesEvidence: aBoolean [
	"Whether a caller is given the group's committed log, for the checker of a run (entriesFrom:; decision T27)."
	givesEvidence := aBoolean
]

{ #category : #deliveries }
TesseraNodeServer >> hand: aRequest operation: aSelector to: aReplica from: aLink [
	"Hand one strict delivery to aReplica as a simulated world hands it (TesseraHome worldServe:; TM5's slice 5i2), { request. operation. a reference to a reply cell }, and answer aLink with the response the home puts on the cell."
	| cell |
	cell := SharedQueue new: 1 producers: #one consumers: #one.
	aReplica send: #worldServe: withArguments: { { { aRequest. aSelector. cell reference } asReadOnlyCopy } asReadOnlyCopy }.
	^ self await: [ cell isEmpty not ] thenAnswer: [ TesseraWire responseBytes: cell next ] from: aLink
]

{ #category : #running }
TesseraNodeServer >> isStopped [
	^ stopped
]

{ #category : #running }
TesseraNodeServer >> listenOn: aPort [
	"Listen at the place aPort (TesseraConnections), on loopback 0 for a port the system chooses, for callers alone; answer the port."
	| number |
	number := group.
	port := connections
		listenOn: aPort
		admitting: [ :context | TesseraWireRoles admitsAtNode: context group: number ]
		whenOpen: [ :link | heard at: link put: self now ].
	^ port
]

{ #category : #private }
TesseraNodeServer >> now [
	^ SystemClock monotonicMillis
]

{ #category : #running }
TesseraNodeServer >> pass [
	"One round: what the machine's trust learned, the connections stepped, the homes' answers sent, every open channel's deliveries taken, idle channels closed."
	stopped ifTrue: [ ^ self ].
	stopWhen value ifTrue: [ ^ self stop ].
	eachPass isNil ifFalse: [ eachPass value ].
	connections step.
	self giveAnswers.
	connections read: connections accepted do: [ :link :payload | self deliver: payload from: link ].
	self sweep
]

{ #category : #accessing }
TesseraNodeServer >> port [
	^ port
]

{ #category : #private }
TesseraNodeServer >> servedFor: aHomeOrNil [
	"{ replica. facts } of the home aHomeOrNil, the first for nil; nil for a home I serve no replica of."
	aHomeOrNil isNil ifTrue: [ ^ homes first ].
	^ homes detect: [ :each | ((each at: 2) at: 2) = aHomeOrNil ] ifNone: [ nil ]
]

{ #category : #initialization }
TesseraNodeServer >> setHomes: someHomes group: aGroupNumber connections: someConnections [
	homes := (someHomes collect: [ :each | { each first. (each at: 2) asReadOnlyCopy } ]) asArray.
	group := aGroupNumber.
	connections := someConnections.
	port := 0.
	waiting := OrderedCollection new.
	heard := Dictionary new.
	sweptAt := self now.
	answerMillis := self class answerMillis.
	idleMillis := self class idleMillis.
	givesEvidence := false.
	stopWhen := [ false ].
	stopped := false
]

{ #category : #running }
TesseraNodeServer >> restMillis [
	"How long I may rest now if no connection ends the rest before (TesseraNodeLoop class >> run:): not at all while a delivery waits for its home, whose answer comes on a cell and ends no rest; else until my connections or the next look at the idle channels are due. What the machine's trust learned meanwhile I take in the next pass."
	waiting isEmpty ifFalse: [ ^ 0 ].
	^ connections restMillis min: sweptAt + (1000 min: idleMillis) - self now
]

{ #category : #running }
TesseraNodeServer >> start [
	"Nothing to begin (TesseraNodeLoop run: starts every loop)."
	^ self
]

{ #category : #accessing }
TesseraNodeServer >> status [
	"{ port. how many channels are open. how many deliveries wait for a home }, read-only."
	^ { port. connections openCount. waiting size } asReadOnlyCopy
]

{ #category : #running }
TesseraNodeServer >> stop [
	stopped := true.
	waiting := OrderedCollection new.
	heard := Dictionary new.
	connections close
]

{ #category : #running }
TesseraNodeServer >> stopWhen: aBlock [
	"Stop once aBlock, asked in each pass, holds (tests; a node's server runs until its process ends)."
	stopWhen := aBlock
]

{ #category : #running }
TesseraNodeServer >> sweep [
	"Once a second: close the channels idle for idleMillis, and forget the closed ones. A channel whose delivery waits for its home is not idle."
	| now |
	now := self now.
	now - sweptAt < (1000 min: idleMillis) ifTrue: [ ^ self ].
	sweptAt := now.
	heard keys asArray do: [ :each |
		(each isClosed not and: [ each isPaused not and: [ now - (heard at: each) >= idleMillis ] ]) ifTrue: [ connections end: each with: 'idle' ].
		each isClosed ifTrue: [ heard removeKey: each ] ]
]

{ #category : #deliveries }
TesseraNodeServer >> await: aBlock thenAnswer: anotherBlock from: aLink [
	"Answer aLink's delivery with anotherBlock's bytes once aBlock, asked in each pass, holds; nothing more is read from aLink before."
	aLink pause.
	waiting addLast: { aLink. aBlock. anotherBlock. self now + answerMillis }.
	^ nil
]

{ #category : #deliveries }
TesseraNodeServer >> factsOf: aServed from: aLink [
	"The bytes of { timeline. homeId. rootOid } of the home aServed, { replica. facts }: as I was given them, or, given no root, with the one the home's replica holds once it has applied the home's opening, nil before: a node learns its root from its log (slice 3c). A home's root never changes, so once told it is kept."
	| facts |
	facts := aServed at: 2.
	(facts at: 3) isNil ifFalse: [ ^ TesseraWire helloBytes: facts ].
	^ self
		request: #rootReference
		with: #()
		of: aServed first
		thenAnswer: [ :reference |
			reference isNil ifFalse: [ aServed at: 2 put: { facts first. facts at: 2. reference oid } asReadOnlyCopy ].
			TesseraWire helloBytes: (aServed at: 2) ]
		from: aLink
]

{ #category : #deliveries }
TesseraNodeServer >> request: aSelector with: someArguments of: aReplica thenAnswer: aBlock from: aLink [
	"Ask aReplica outside its queue, and answer aLink with the bytes that aBlock makes of what it answers."
	| future |
	future := (aReplica request: aSelector withArguments: someArguments) observation.
	^ self await: [ future isPending not ] thenAnswer: [ aBlock value: future value ] from: aLink
]

{ #category : #deliveries }
TesseraNodeServer >> answering: aBlock [
	"aBlock's bytes, or a refusal naming the failure on which the home, or the wire, fails: serving goes on."
	^ aBlock
		on: Error
		do: [ :e | e return: (TesseraWire errorBytes: 'the node failed on the delivery: ' , e class name , ': ' , (e messageText ifNil: [ '' ])) ]
]

{ #category : #initialization }
TesseraNodeServer >> eachPass: aBlock [
	"Value aBlock at the beginning of each pass, before anything that came is judged: what the machine's trust learned elsewhere (TesseraSharedTrust)."
	eachPass := aBlock
]
