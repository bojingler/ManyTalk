"I am one connection between two machines from its carrier's handshake to its end (TESSERA §6.5.4; the TESSERA session's TM7 design, slice 7d): whoever holds me (TesseraConnections) steps me in its passes without ever waiting on me.

stepAt: moves the opening on as far as the bytes that arrived allow, and answers the open channel (TesseraChannel), or nil while it is under way: first the carrier's handshake, then this side's opening message and the other side's (TesseraOpening), the initiator's before the responder's. A place in the machine's pools (TesseraChannelPools) is taken once the peer's proof has verified, and by a responder before it answers, so that a connection for which there is no place is closed in place of accepting a protocol message. Four bytes give an opening message's length, and a length beyond the opening bound ends the connection with nothing more read. An opening still under way at the deadline ends too, and so does one whose initiator sent more than its opening message before it was answered.

Once I am open, nextPayload and write: carry the frames of the wire (TesseraFrames), and channel says who the peer is and in which role it speaks. Before that both refuse. meetFloor: closes me where a floor just installed refuses the peer's credential or the one this machine opened me with; what had arrived and was not read is gone with me. close gives my place back.

Reading waits for nothing where somebody watches my connection with others (watched, then arrived whenever it has something): I then ask the connection for bytes only after arrived, once, and again only behind a large piece, which is seldom the last. Nobody watching, I ask each time, for a millisecond at most. openWithin: and nextPayloadWithin: wait, for a client that has nothing else to do.

A machine asks the issuer to certify its key on a connection of the same kind, which never opens (§6.5.3, 'Enrollment'): with a TesseraKeyAsking in the place of the opening I send its request, give it the answer and close (isDone), and at the identity authority's door a desk answers such a request in place of an opening message. Such a connection is pending for as long as it lasts, takes no place in the pools and carries nothing else.

Every failure is a TesseraTrustRefused, a TesseraFrameError or a NetError, on which my owner closes me and sends nothing. My socket is a NetSocket, or whatever answers its messages."
Class {
	#name : #TesseraChannelLink,
	#superclass : #IdentityObject,
	#instVars : [ 'socket', 'opening', 'pools', 'deadline', 'secured', 'length', 'channel', 'reader', 'closed', 'ready', 'whenOpen', 'rekeyedAt', 'failure', 'paused', 'desk', 'done' ],
	#category : 'Tessera-Net'
}

{ #category : #'instance creation' }
TesseraChannelLink class >> initiate: aSocket trust: aTrust role: aRole to: aMachineId role: aPeerRole pools: somePools at: aReading [
	"The link over aSocket, which this machine just connected, on which it opens as aRole a channel to aMachineId as aPeerRole (TesseraOpening initiate:role:to:role:exporter:). aReading is the monotonic timer's, in microseconds, at the attempt to connect: the opening deadline runs from it (§6.5.4)."
	^ self new
		setSocket: aSocket
		opening: (TesseraOpening initiate: aTrust role: aRole to: aMachineId role: aPeerRole exporter: [ :context | aSocket exporterFor: context ])
		pools: somePools
		at: aReading
]

{ #category : #'instance creation' }
TesseraChannelLink class >> respond: aSocket trust: aTrust admitting: aBlock pools: somePools at: aReading [
	"The link over aSocket, which this machine accepted when its monotonic timer read aReading, in microseconds; aBlock answers whether the path admits a TesseraChannelContext."
	^ self new
		setSocket: aSocket
		opening: (TesseraOpening respond: aTrust admitting: aBlock exporter: [ :context | aSocket exporterFor: context ])
		pools: somePools
		at: aReading
]

{ #category : #accessing }
TesseraChannelLink >> channel [
	"The open channel, a TesseraChannel, or nil before both proofs verified and after I closed."
	^ closed ifTrue: [ nil ] ifFalse: [ channel ]
]

{ #category : #ending }
TesseraChannelLink >> close [
	"Close the connection and give my place in the pools back, once."
	closed ifTrue: [ ^ self ].
	closed := true.
	channel isNil ifFalse: [ pools leave: channel ].
	reader := nil.
	socket close
]

{ #category : #testing }
TesseraChannelLink >> isClosed [
	^ closed
]

{ #category : #testing }
TesseraChannelLink >> isOpen [
	"Whether protocol messages may pass."
	^ self channel notNil
]

{ #category : #ending }
TesseraChannelLink >> meetFloor: aFloor [
	"aFloor was just installed: close where it refuses either credential of my channel (§6.5.4, 'Ending'); whether I am closed. An opening under way judges by it itself."
	(self isOpen and: [ channel isRefusedBy: aFloor ]) ifTrue: [ self close ].
	^ closed
]

{ #category : #opening }
TesseraChannelLink >> nextOpeningMessage [
	"The peer's opening message without its length, once it has arrived whole; nil before. TesseraTrustRefused at a length beyond the opening bound."
	[ socket available >= (length ifNil: [ 4 ]) ] whileFalse: [ self pull ifFalse: [ ^ nil ] ].
	length isNil ifTrue: [
		length := TesseraTrustRecords openingLengthOf: (socket take: 4).
		^ self nextOpeningMessage ].
	^ socket take: length
]

{ #category : #messages }
TesseraChannelLink >> nextPayload [
	"The next frame's payload once it has arrived whole, nil before (TesseraFrameReader nextPayload). TesseraTrustRefused while I am not open."
	self isOpen ifFalse: [ ^ TesseraTrustRefused new signal: 'a protocol message on a link that is not open' ].
	^ reader nextPayload
]

{ #category : #opening }
TesseraChannelLink >> openWith: aChannel [
	"Take aChannel's place in the pools and give the connection's pending place back. Frames may stand behind the opening message already."
	(pools admit: aChannel) ifFalse: [ ^ TesseraTrustRefused new signal: 'no place for a further channel' ].
	channel := aChannel.
	reader := TesseraFrameReader on: self.
	self lookAgain.
	socket opened
]

{ #category : #opening }
TesseraChannelLink >> pull [
	"One more chunk: true when bytes arrived, false when none did; NetError when the connection ended."
	| pulled |
	pulled := self tesseraPull: 1.
	pulled = #closed ifTrue: [ ^ NetError signal: 'the connection ended during its opening' ].
	^ pulled = #data
]

{ #category : #initialization }
TesseraChannelLink >> setSocket: aSocket opening: anOpening pools: somePools at: aReading [
	socket := aSocket.
	opening := anOpening.
	pools := somePools.
	deadline := aReading + TesseraProfile openingDeadlineMicros.
	rekeyedAt := aReading.
	secured := false.
	length := nil.
	channel := nil.
	reader := nil.
	closed := false.
	ready := nil.
	whenOpen := nil.
	failure := nil.
	paused := false.
	desk := nil.
	done := false.
	socket secureAs: (opening side = 0 ifTrue: [ #initiator ] ifFalse: [ #responder ])
]

{ #category : #accessing }
TesseraChannelLink >> socket [
	^ socket
]

{ #category : #opening }
TesseraChannelLink >> stepAt: aReading [
	"Move the opening on, the monotonic timer reading aReading; the open channel, or nil while the opening is under way, and after a connection on which a key was asked for has ended (isDone). My class comment names the failures."
	| body |
	closed ifTrue: [ ^ NetError signal: 'the link is closed' ].
	channel isNil ifFalse: [ ^ channel ].
	(self isLateAt: aReading) ifTrue: [ ^ TesseraTrustRefused new signal: 'an opening not done at the opening deadline' ].
	secured ifFalse: [
		socket isSecured ifFalse: [
			ready isNil ifFalse: [ ready := false ].
			^ nil ].
		secured := true.
		opening side = 0 ifTrue: [ socket write: opening message ] ].
	body := self nextOpeningMessage.
	body isNil ifTrue: [ ^ nil ].
	(opening side = 1 and: [ socket available > 0 ]) ifTrue: [ ^ TesseraTrustRefused new signal: 'bytes behind an opening message that is not answered yet' ].
	(desk notNil and: [ desk isRequest: body ]) ifTrue: [
		socket write: (desk answer: body exporter: [ :context | socket exporterFor: context ]).
		^ self finish ].
	opening receive: body.
	opening channel isNil ifTrue: [ ^ self finish ].
	self openWith: opening channel.
	opening side = 1 ifTrue: [ socket write: opening message ].
	whenOpen isNil ifFalse: [ whenOpen value: self ].
	^ channel
]

{ #category : #messages }
TesseraChannelLink >> write: aPayload [
	"Send aPayload as one frame. TesseraTrustRefused while I am not open."
	self isOpen ifFalse: [ ^ TesseraTrustRefused new signal: 'a protocol message on a link that is not open' ].
	TesseraFrames write: aPayload on: socket
]

{ #category : #watching }
TesseraChannelLink >> lookAgain [
	"I may hold more than was taken from me: whoever watches is to come back without waiting."
	ready isNil ifFalse: [ ready := true ]
]

{ #category : #testing }
TesseraChannelLink >> isLateAt: aReading [
	"Whether the opening is still under way at its deadline."
	^ channel isNil and: [ aReading >= deadline ]
]

{ #category : #testing }
TesseraChannelLink >> isInitiator [
	"Whether this machine made the connection."
	^ opening side = 0
]

{ #category : #watching }
TesseraChannelLink >> watched [
	"From now on somebody watches my connection with others, and says when it has something (arrived)."
	ready := false
]

{ #category : #watching }
TesseraChannelLink >> arrived [
	"My connection has something: bytes, its end, or the end of its handshake (NetSocket class readyAmong:timeoutMillis:)."
	ready := true
]

{ #category : #testing }
TesseraChannelLink >> hasArrived [
	"Whether a step or a read may find something: always where nobody watches my connection; never while I am paused."
	^ paused not and: [ ready ~~ false ]
]

{ #category : #bytes }
TesseraChannelLink >> available [
	"How many bytes were read and not taken (NetSocket available)."
	^ socket available
]

{ #category : #bytes }
TesseraChannelLink >> take: aCount [
	^ socket take: aCount
]

{ #category : #bytes }
TesseraChannelLink >> tesseraPull: milliseconds [
	"One more chunk of my connection behind the bytes it holds (NetSocket tesseraPull:). Watched, I ask it only once it is said to have something, and again only behind a piece of 4,096 bytes or more: asking a connection that has nothing costs the whole time limit."
	| before pulled |
	ready == false ifTrue: [ ^ #none ].
	before := socket available.
	pulled := socket tesseraPull: milliseconds.
	(ready == true and: [ socket available - before < 4096 ]) ifTrue: [ ready := false ].
	^ pulled
]

{ #category : #opening }
TesseraChannelLink >> whenOpen: aBlock [
	"Value aBlock with me once my channel is open, before anything is read from it."
	whenOpen := aBlock
]

{ #category : #opening }
TesseraChannelLink >> openWaiting [
	"Step until my channel is open, waiting for the peer, and answer it; a failure, the opening deadline among them, closes me and is signalled. For a client with nothing else to do."
	^ [ | var opened |
		[ (opened := self stepAt: SystemClock monotonicMillis * 1000) isNil ] whileTrue: [
			NetSocket readyAmong: { socket } timeoutMillis: 100 ].
		opened ] ifCurtailed: [ self close ]
]

{ #category : #messages }
TesseraChannelLink >> nextPayloadWithin: milliseconds [
	"The next frame's payload, waiting for it at most milliseconds; NetError when none has arrived whole by then. For a client with nothing else to do."
	| limit var payload |
	limit := SystemClock monotonicMillis + milliseconds.
	[ (payload := self nextPayload) isNil ] whileTrue: [ | left |
		left := limit - SystemClock monotonicMillis.
		left > 0 ifFalse: [ ^ NetError signal: 'no frame within ' , milliseconds printString , ' ms' ].
		NetSocket readyAmong: { socket } timeoutMillis: left ].
	^ payload
]

{ #category : #rekeying }
TesseraChannelLink >> rekeyIfDueAt: aReading [
	"Change the carrier's keys where the last change, or the connection's start, is an hour old (Appendix A.2, Secure channel); the carrier changes them every 2^24 records by itself. It says nothing about the credentials (§6.5.4, 'Rekeying is not renewal'). Answer whether they were changed."
	(self isOpen and: [ aReading - rekeyedAt >= TesseraProfile rekeyIntervalMicros ]) ifFalse: [ ^ false ].
	rekeyedAt := aReading.
	socket rekey.
	^ true
]

{ #category : #ending }
TesseraChannelLink >> closeBecause: aString [
	"Close, and keep why, for whoever looks after me (failure)."
	closed ifTrue: [ ^ self ].
	failure := aString.
	self close
]

{ #category : #accessing }
TesseraChannelLink >> failure [
	"Why I was closed (closeBecause:), or nil."
	^ failure
]

{ #category : #accessing }
TesseraChannelLink >> peerMachine [
	"The machine at the other end as the opening's context names it, closed or open, or nil before a responder was sent one. It is proved only on an open channel: for notes."
	| context |
	context := opening context.
	context isNil ifTrue: [ ^ nil ].
	^ self isInitiator ifTrue: [ context responder ] ifFalse: [ context initiator ]
]

{ #category : #testing }
TesseraChannelLink >> isPaused [
	^ paused
]

{ #category : #messages }
TesseraChannelLink >> pause [
	"Read nothing more from me until resume, for an owner that answers one request before it takes the next: what the peer sends meanwhile waits in the connection, and its bounds hold the peer back."
	paused := true
]

{ #category : #messages }
TesseraChannelLink >> resume [
	"I may be read again, and may hold something."
	paused := false.
	self lookAgain
]

{ #category : #opening }
TesseraChannelLink >> finish [
	"One request to certify a key and its answer have passed: that is all that such a connection carries (§6.5.3, 'What enrollment does not open')."
	done := true.
	self close.
	^ nil
]

{ #category : #testing }
TesseraChannelLink >> isDone [
	"Whether I carried a request to certify a key and its answer, and closed for that reason and no other."
	^ done
]

{ #category : #opening }
TesseraChannelLink >> desk: aDesk [
	"Who answers a request to certify a key that comes in place of an opening message (isRequest:, answer:exporter:, as TesseraIssuerDesk): on the path of the identity authority alone. Without one such a message is malformed."
	desk := aDesk
]

{ #category : #opening }
TesseraChannelLink >> answerWaiting [
	"Step until the key I ask for was answered and I closed, waiting for the peer; a failure, the opening deadline among them, closes me and is signalled. For a machine with nothing else to do."
	[
		[ self stepAt: SystemClock monotonicMillis * 1000.
		closed ] whileFalse: [ NetSocket readyAmong: { socket } timeoutMillis: 100 ] ] ifCurtailed: [ self close ]
]

{ #category : #'instance creation' }
TesseraChannelLink class >> ask: aSocket with: anAsking at: aReading [
	"The link over aSocket, which this machine just connected, on which anAsking (TesseraKeyAsking), told what to ask, asks the issuer to certify a key. It opens no channel and takes no place in the pools."
	^ self new setSocket: aSocket opening: anAsking pools: nil at: aReading
]
