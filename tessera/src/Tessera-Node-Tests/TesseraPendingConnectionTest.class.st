"What a connection may do that is not an open channel (TESSERA §7.10, 'Nothing else on the connection', 'An opening that is too long' and 'No order, no rotation'; §6.5.3, 'What enrollment does not open'; §6.5.4; TM7's slice 7z), beside TesseraChannelLinkTest and TesseraEnrollmentTest. The machine asked is the identity authority's, whose loop runs over loopback connections with 4 pending places (TesseraFewPlaces); the asker is the test itself, which writes and reads the bytes of its connection (rawConnection, messageOn:).

The cases: a protocol message behind the answer to an enrollment is not delivered and ends the connection; enrollments that were answered and not ended hold pending places and none in the pools; a connection ends at the opening deadline whatever has come on it; a length beyond the opening bound is read no further, and one at the bound waits for the deadline; hundreds of both leave the heap as it was; a request for a rotation, sent on an open channel, moves nothing."
Class {
	#name : #TesseraPendingConnectionTest,
	#superclass : #TesseraKeyRotationTest,
	#instVars : [ 'sockets' ],
	#category : 'Tessera-Node-Tests'
}

{ #category : #accessing }
TesseraPendingConnectionTest class >> testSelectors [
	"My own cases alone, not those of my superclass."
	^ #(#testNothingIsDeliveredBehindTheAnswer #testAnsweredEnrollmentsHoldPendingPlaces #testEveryStateEndsAtTheDeadline #testALengthOverTheBoundIsReadNoFurther #testMemoryDoesNotGrowWithTheConnectionsTried #testARotationAskedForOnAChannelMovesNothing)
]

{ #category : #running }
TesseraPendingConnectionTest >> setUp [
	sockets := OrderedCollection new.
	super setUp
]

{ #category : #running }
TesseraPendingConnectionTest >> tearDown [
	sockets do: [ :each | each close ].
	super tearDown
]

{ #category : #helpers }
TesseraPendingConnectionTest >> serve: aBlock [
	"super, the authority's machine having few places."
	loop := TesseraAuthorityLoop authority: authority home: 1 inbox: nil connections: (TesseraFewPlaces trust: authority trust).
	aBlock value: loop.
	port := loop listenOn: 0
]

{ #category : #helpers }
TesseraPendingConnectionTest >> rawConnection [
	"A connection to the authority's port, its carrier's handshake done, on which nothing was sent."
	| socket |
	socket := TesseraConnections beginAt: port millis: 2000.
	sockets addLast: socket.
	socket secureAs: #initiator.
	self stepUntil: [ socket isSecured ].
	^ socket
]

{ #category : #helpers }
TesseraPendingConnectionTest >> messageOn: aSocket [
	"The next message on aSocket, without the four bytes that state its length."
	| var length |
	length := nil.
	self stepUntil: [
		aSocket tesseraPull: 1.
		(length isNil and: [ aSocket available >= 4 ]) ifTrue: [ length := TesseraTrustRecords openingLengthOf: (aSocket take: 4) ].
		length notNil and: [ aSocket available >= length ] ].
	^ aSocket take: length
]

{ #category : #helpers }
TesseraPendingConnectionTest >> enroll: aStore over: aSocket [
	"aStore's machine asks on aSocket and takes the answer, and leaves the connection open."
	| asking |
	asking := aStore enrollmentOver: [ :context | aSocket exporterFor: context ].
	aSocket write: asking message.
	asking receive: (self messageOn: aSocket).
	self assert: aStore isCertified
]

{ #category : #helpers }
TesseraPendingConnectionTest >> callerStore: aName [
	self expect: aName roles: { TesseraTrustRecords caller: aName utf8Encoded }.
	^ self storeOf: aName number: 1
]

{ #category : #tests }
TesseraPendingConnectionTest >> testNothingIsDeliveredBehindTheAnswer [
	"§7.10, 'Nothing else on the connection', after the answer: a caller that was just certified asks for a session on the connection on which it enrolled. The authority issues none and closes the connection; on a channel the same bytes are answered."
	| store socket request count link began |
	store := self callerStore: 'bob'.
	began := loop connections reading.
	socket := self rawConnection.
	self enroll: store over: socket.
	self assert: loop connections openingCount equals: 1.
	request := TesseraAuthorityWire sessionRequest: 'bob'.
	count := authority journal records size.
	socket write: (TesseraFrames frameOf: request).
	self stepUntil: [ loop connections openingCount = 0 ].
	self assert: loop connections reading - began < TesseraProfile openingDeadlineMicros.
	self rounds: 10.
	self assert: authority journal records size equals: count.
	self assert: loop connections accepted isEmpty.
	self stepUntil: [ (socket tesseraPull: 1) = #closed ].
	self assert: socket available equals: 0.
	link := self channelOf: store.
	link write: request.
	self stepUntil: [ link nextPayload notNil ].
	self assert: authority journal records size > count
]

{ #category : #tests }
TesseraPendingConnectionTest >> testAnsweredEnrollmentsHoldPendingPlaces [
	"§7.10, 'Nothing else on the connection': a place among the pending connections for as long as the connection lasts, and none in either pool. Four askers have their answers and do not end their connections; the fifth is not taken until one of them does."
	| names held fifth link |
	names := #('bob' 'node-4' 'eve' 'node-5').
	held := names collect: [ :each | | store socket |
		store := each size = 3 ifTrue: [ self callerStore: each ] ifFalse: [ self expect: each. self storeOf: each number: 1 ].
		socket := self rawConnection.
		self enroll: store over: socket.
		socket ].
	self assert: loop connections openingCount equals: 4.
	self assert: loop connections pools callers equals: 0.
	self assert: loop connections pools others equals: 0.
	self assert: loop connections openCount equals: 0.
	self expect: 'node-6'.
	fifth := self storeOf: 'node-6' number: 1.
	link := (self connectionsOf: fifth) askAt: port millis: 2000 with: [ :exporter | fifth enrollmentOver: exporter ].
	self rounds: 100.
	self deny: link isClosed.
	self deny: fifth isCertified.
	self assert: loop connections openingCount equals: 4.
	held first close.
	self stepUntil: [ link isClosed ].
	self assert: link isDone.
	self assert: fifth isCertified
]

{ #category : #tests }
TesseraPendingConnectionTest >> testEveryStateEndsAtTheDeadline [
	"§7.10, 'Nothing else on the connection': closed at the opening deadline in whatever state it is. One connection has no carrier, one sent nothing over it, one sent half of its request, and one has its answer."
	| began silent half answered store asking message until |
	began := loop connections reading.
	sockets addLast: (NetSocket connectToPort: port timeoutMillis: 2000).
	silent := self rawConnection.
	half := self rawConnection.
	store := self callerStore: 'bob'.
	asking := store enrollmentOver: [ :context | half exporterFor: context ].
	message := asking message.
	half write: (message copyFrom: 1 to: message size // 2).
	answered := self rawConnection.
	self enroll: store over: answered.
	self stepUntil: [ loop connections openingCount = 4 ].
	until := loop connections reading + TesseraProfile openingDeadlineMicros.
	loop connections stepAt: began + TesseraProfile openingDeadlineMicros - 1.
	self assert: loop connections openingCount equals: 4.
	loop connections stepAt: until.
	self assert: loop connections openingCount equals: 0.
	{ silent. half. answered } do: [ :each | self stepUntil: [ (each tesseraPull: 1) = #closed ] ].
	self assert: (self standingOf: 'bob') equals: 1
]

{ #category : #tests }
TesseraPendingConnectionTest >> testALengthOverTheBoundIsReadNoFurther [
	"§7.10, 'An opening that is too long': one byte over the bound, and nothing after the four bytes is read; the length at the bound and then nothing, and the connection ends at the deadline; and of a number of connections tried nothing stays."
	| bound var pair var link answering |
	bound := TesseraProfile openingBound.
	answering := [ :length | | made |
		pair := TesseraStandInSocket pairNamed: 'one' chunk: 4 handshake: 1.
		pair first secureAs: #initiator.
		made := TesseraChannelLink respond: pair last trust: authority trust admitting: [ :context | true ] pools: TesseraChannelPools new at: 0.
		pair first write: (ByteArray withAll: { 0. length // 65536. length // 256 \\ 256. length \\ 256 }).
		made ].
	link := answering value: bound + 1.
	pair first write: #[7 7 7 7 7 7 7].
	self assert: (self refusalOf: [ link stepAt: 1 ]) equals: 'an opening message over the opening bound'.
	self assert: pair last arrivedSize equals: 7.
	self assert: pair last available equals: 0.
	link := answering value: bound.
	self assert: (link stepAt: 1) isNil.
	self assert: (link stepAt: TesseraProfile openingDeadlineMicros - 1) isNil.
	self assert: (self refusalOf: [ link stepAt: TesseraProfile openingDeadlineMicros ]) equals: 'an opening not done at the opening deadline'.
	20 timesRepeat: [
		self rawConnection write: #[0 2 0 1 7 7 7].
		self stepUntil: [ loop connections openingCount = 0 ] ].
	self rounds: 2.
	self assert: (loop connections instVarNamed: 'links') isEmpty
]

{ #category : #tests }
TesseraPendingConnectionTest >> testARotationAskedForOnAChannelMovesNothing [
	"§7.10, 'Both halves are needed' and §6.5.3: a request for a rotation belongs on a connection of its own. Sent on the machine's open channel, bound to that very connection, signed by both keys and with the code, on an order that stands, it is not acted on, and the channel ends; the same machine asks on a connection of its own and rotates."
	| keeper var link order floor |
	keeper := self stayingKeeperOf: 'node-4'.
	order := authority issuer order: 'node-4' utf8Encoded caller: 'ops' utf8Encoded key: #[1].
	(rings at: 'node-4') add: 'other'.
	floor := authority issuer floor sequence.
	#(1 5) do: [ :start | | asking message |
		link := self channelOf: keeper store.
		asking := TesseraKeyAsking for: keeper trust provisioning: 1 secret: 'node-4.p1' at: TesseraTestDeployment authorityMachine exporter: [ :context | link socket exporterFor: context ].
		message := asking rotateFrom: keeper trust keyName to: 'other' order: order.
		link write: (message copyFrom: start to: message size).
		self stepUntil: [ link isClosed or: [ (link tesseraPull: 1) = #closed ] ] ].
	self assert: self rotations equals: 0.
	self assert: (authority issuer ordersOf: 'node-4' utf8Encoded) asArray equals: { order }.
	self assert: authority issuer floor sequence equals: floor.
	self assert: authority contestedMachines isEmpty.
	self assert: (self as: keeper trust secret: 'node-4.p1' ask: [ :asking | asking toRotateFrom: keeper trust keyName to: 'other' order: order ]).
	self assert: self rotations equals: 1
]

{ #category : #helpers }
TesseraPendingConnectionTest >> liveWordsAfter: aCount [
	"The words alive on the heap, after a collection, once aCount connections were tried and are gone: by turns one that states a length over the opening bound, and one at the bound that sends a kilobyte and leaves."
	| bound tooLong cutShort |
	bound := TesseraProfile openingBound.
	tooLong := (self lengthBytes: bound + 1) , (ByteArray new: 1024).
	cutShort := (self lengthBytes: bound) , (ByteArray new: 1024).
	1 to: aCount do: [ :each | | socket |
		socket := self rawConnection.
		socket write: (each odd ifTrue: [ tooLong ] ifFalse: [ cutShort ]).
		each odd ifFalse: [
			self rounds: 1.
			socket close ].
		self stepUntil: [ loop connections openingCount = 0 ].
		socket close.
		sockets removeLast ].
	self rounds: 2.
	RuntimeDiagnostics collectGarbage.
	^ RuntimeDiagnostics collections at: 4
]

{ #category : #helpers }
TesseraPendingConnectionTest >> lengthBytes: aLength [
	"The four bytes before an opening message that state its length."
	^ ByteArray withAll: { 0. aLength // 65536. aLength // 256 \\ 256. aLength \\ 256 }
]

{ #category : #tests }
TesseraPendingConnectionTest >> testMemoryDoesNotGrowWithTheConnectionsTried [
	"§7.10, 'An opening that is too long': 'memory use must not grow with the number of connections tried'. The heap is one for the process, and under the parallel executor other tests fill it at the same time: it is read only under the reference executor, where this one runs alone, and which is known by its virtual clock."
	| began before after |
	began := SystemClock monotonicMillis.
	SystemClock sleepMillis: 50.
	SystemClock monotonicMillis - began >= 40 ifTrue: [ ^ self skip: 'other tests share the heap: it is read under the reference executor' ].
	before := self liveWordsAfter: 50.
	after := self liveWordsAfter: 300.
	Transcript show: '300 connections with an opening too long or cut short: ' , (after - before) printString , ' words more alive on the heap than after 50'; cr.
	self assert: after - before < 300 description: (after - before) printString , ' words'
]
