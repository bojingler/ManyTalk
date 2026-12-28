"I am one connection between two machines from its carrier's handshake to its end (TESSERA §6.5.4; the TESSERA session's TM7 design, slice 7d): whoever holds me (TesseraConnections) steps me in its passes without ever waiting on me.

stepAt: moves the opening on as far as the bytes that arrived allow, and answers the open channel (TesseraChannel), or nil while it is under way: first the connection itself, where this machine began it and it is not made yet, and the carrier's handshake, then this side's opening message and the other side's (TesseraOpening), the initiator's before the responder's. A place in the machine's pools (TesseraChannelPools) is taken once the peer's proof has verified, and by a responder before it answers, so that a connection for which there is no place is closed in place of accepting a protocol message. Four bytes give an opening message's length, and a length beyond the opening bound ends the connection with nothing more read. An opening still under way at the deadline ends too, and so does one whose initiator sent more than its opening message before it was answered.

Once I am open, nextPayload and write: carry the frames of the wire (TesseraFrames), and channel says who the peer is and in which role it speaks. Before that both refuse. meetFloor: closes me where a floor just installed refuses the peer's credential or the one this machine opened me with; what had arrived and was not read is gone with me. close gives my place back.

Writing waits for nobody either. What my connection does not take at once stays with me in order (send:), and my owner's passes send it on (flushAt:); a peer that takes nothing of it for stallMicros, and a frame beyond waitingMaximum, end me. isCrowded says that enough waits for a sender with a choice to leave a message out, and for my owner not to hear a peer's next request. A byte counts as taken once the connection has sealed it.

Reading waits for nothing where somebody watches my connection with others (watched, then arrived whenever it has something): I then ask the connection for bytes only after arrived, once, and again only behind a large piece, which is seldom the last. Nobody watching, I ask each time, for a millisecond at most. openWaiting, answerWaiting and nextPayloadWithin: wait, for a client that has nothing else to do.

Where a path forgets its connections, as a firewall does that starts again, neither side is told: what is written waits in the system for minutes, and nothing comes. So I end for silence (TM7's slice 7n), and the rule is the same in every role. The side that accepted the connection gives a sign of life (TesseraFrames sign) where it read bytes of a message and wrote nothing for lookMicros since; the side that made it ends me where it wrote and read nothing at all, not even a sign, for silenceMicros since. Whichever of the two it is, whoever steps me calls lookAt:, and I count looks, one in lookMicros at most, and not the time alone: a process that stood still, or a machine that slept, has made one look in all that while and ends nothing for it. Two idle sides send nothing and may stay so for any time, and a sign is never answered. The accepting side ends nothing for silence: it could not open me again, and a client that makes one request after another steps nobody between them. It may give up a link on which nothing was asked for long (isIdleFor:; TesseraConnections endIdleAfter:). Whatever bytes arrive count, so that a large frame may take its time.

A machine asks the issuer to certify its key on a connection of the same kind, which never opens (§6.5.3, 'Enrollment'): with a TesseraKeyAsking in the place of the opening I send its request, give it the answer and close (isDone), and at the identity authority's door a desk answers such a request in place of an opening message; there I close after the asker, or at the opening deadline, so that the answer leaves whole. Such a connection is pending for as long as it lasts, takes no place in the pools and carries nothing else.

Every failure is a TesseraTrustRefused, a TesseraFrameError or a NetError, on which my owner closes me and sends nothing. My socket is a NetSocket, or whatever answers its messages."
Class {
	#name : #TesseraChannelLink,
	#superclass : #IdentityObject,
	#instVars : [ 'socket', 'opening', 'pools', 'deadline', 'secured', 'length', 'channel', 'reader', 'closed', 'ready', 'whenOpen', 'rekeyedAt', 'failure', 'paused', 'desk', 'done', 'waiting', 'waitingSize', 'movedAt', 'untaken', 'unanswered', 'looks', 'lookDueAt', 'idle' ],
	#category : 'Tessera-Net'
}

{ #category : #'instance creation' }
TesseraChannelLink class >> initiate: aSocket trust: aTrust role: aRole to: aMachineId role: aPeerRole pools: somePools at: aReading [
	"The link over aSocket, which this machine just connected or began to connect, on which it opens as aRole a channel to aMachineId as aPeerRole (TesseraOpening initiate:role:to:role:exporter:). aReading is the monotonic timer's, in microseconds, at the attempt to connect: the opening deadline runs from it (§6.5.4)."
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
	waiting := OrderedCollection new.
	waitingSize := 0.
	movedAt := nil.
	untaken := false.
	unanswered := false.
	looks := 0.
	idle := 0.
	lookDueAt := aReading.
	socket secureAs: (opening side = 0 ifTrue: [ #initiator ] ifFalse: [ #responder ])
]

{ #category : #accessing }
TesseraChannelLink >> socket [
	^ socket
]

{ #category : #opening }
TesseraChannelLink >> judging: aBlock [
	"aBlock's answer, where it reads what a party sent that has proved nothing yet. Each reader refuses what it cannot read; where one of them meets a value of a kind that it did not expect all the same, that is a TesseraTrustRefused here, so that no such message ends more than its connection. Nothing else is taken for the message's fault: what this machine lacks or cannot write stays what it is, and ends the process if nobody handles it, as a stop does."
	^ aBlock on: MessageNotUnderstood, SubscriptOutOfBounds, KeyNotFound, InvalidArgument, TesseraEncodingError do: [ :e |
		e return: (TesseraTrustRefused new signal: 'malformed: ' , e class name , ', ' , (e messageText ifNil: [ '' ])) ]
]

{ #category : #opening }
TesseraChannelLink >> stepAt: aReading [
	"Move the opening on, the monotonic timer reading aReading; the open channel, or nil while the opening is under way, and on a connection on which a key was asked for (isDone). My class comment names the failures."
	| body |
	closed ifTrue: [ ^ NetError signal: 'the link is closed' ].
	channel isNil ifFalse: [ ^ channel ].
	done ifTrue: [ ^ self leaveAt: aReading ].
	(self isLateAt: aReading) ifTrue: [ ^ TesseraTrustRefused new signal: 'an opening not done at the opening deadline' ].
	secured ifFalse: [
		socket isSecured ifFalse: [
			ready isNil ifFalse: [ ready := false ].
			^ nil ].
		secured := true.
		opening side = 0 ifTrue: [ self send: opening message ] ].
	body := self nextOpeningMessage.
	body isNil ifTrue: [ ^ nil ].
	(opening side = 1 and: [ socket available > 0 ]) ifTrue: [ ^ TesseraTrustRefused new signal: 'bytes behind an opening message that is not answered yet' ].
	(desk notNil and: [ self judging: [ desk isRequest: body ] ]) ifTrue: [
		self send: (self judging: [ desk answer: body exporter: [ :context | socket exporterFor: context ] ]).
		done := true.
		^ nil ].
	self judging: [ opening receive: body ].
	opening channel isNil ifTrue: [
		done := true.
		self close.
		^ nil ].
	self openWith: opening channel.
	opening side = 1 ifTrue: [ self send: opening message ].
	whenOpen isNil ifFalse: [ whenOpen value: self ].
	^ channel
]

{ #category : #testing }
TesseraChannelLink >> isUntaken [
	"Whether this machine began my connection and it was refused, or not made in its time (NetSocket wasNotMade): nobody was there. Whoever ends me asks it before (TesseraConnections end:because:), and it stays so then."
	untaken ifFalse: [ untaken := secured not and: [ self isInitiator and: [ socket wasNotMade ] ] ].
	^ untaken
]

{ #category : #messages }
TesseraChannelLink >> write: aPayload [
	"Send aPayload as one frame, waiting for the peer hardly at all (send:). TesseraTrustRefused while I am not open; TesseraFrameError for a payload beyond the frame bound."
	self isOpen ifFalse: [ ^ TesseraTrustRefused new signal: 'a protocol message on a link that is not open' ].
	self send: (TesseraFrames frameOf: aPayload)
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
	pulled = #data ifTrue: [ self passed: self isInitiator not ].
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
		[ (opened := self stepAt: SystemClock monotonicMillis * 1000) isNil ] whileTrue: [ self restAtMost: 100 ].
		opened ] ifCurtailed: [ self close ]
]

{ #category : #messages }
TesseraChannelLink >> nextPayloadWithin: milliseconds [
	"The next frame's payload, waiting for it at most milliseconds; NetError when none has arrived whole by then, and where the peer is silent for silenceMicros, which closes me (lookAt:). For a client with nothing else to do."
	| limit var payload |
	limit := SystemClock monotonicMillis + milliseconds.
	[ (payload := self nextPayload) isNil ] whileTrue: [ | now |
		now := SystemClock monotonicMillis.
		now < limit ifFalse: [ ^ NetError signal: 'no frame within ' , milliseconds printString , ' ms' ].
		[ self lookAt: now * 1000 ] ifCurtailed: [ self close ].
		self restAtMost: (limit min: lookDueAt // 1000) - now ].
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

{ #category : #testing }
TesseraChannelLink >> isDone [
	"Whether a request to certify a key and its answer passed on me, which opens no channel: the asker has closed then, the answering side closes after it (leaveAt:)."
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
		closed ] whileFalse: [ self restAtMost: 100 ] ] ifCurtailed: [ self close ]
]

{ #category : #'instance creation' }
TesseraChannelLink class >> ask: aSocket with: anAsking at: aReading [
	"The link over aSocket, which this machine just connected, on which anAsking (TesseraKeyAsking), told what to ask, asks the issuer to certify a key. It opens no channel and takes no place in the pools."
	^ self new setSocket: aSocket opening: anAsking pools: nil at: aReading
]

{ #category : #bounds }
TesseraChannelLink class >> patienceMillis [
	"How long a frame may be waited for where nothing waits before it: a large one leaves in one go when the peer reads, and a peer that does not read costs this once."
	^ 10
]

{ #category : #bounds }
TesseraChannelLink class >> stallMicros [
	"How long a peer may take nothing of what waits for it before the link ends: 10 s, the profile's stall time (§6.5.4, L1983; Appendix A)."
	^ 10000000
]

{ #category : #bounds }
TesseraChannelLink class >> crowdedBytes [
	"From how many waiting bytes on a link is crowded (isCrowded): 1 MiB, the profile's unsent bound (§6.5.4, L1983; Appendix A)."
	^ 1048576
]

{ #category : #bounds }
TesseraChannelLink class >> waitingMaximum [
	"The most bytes that wait on a link: 32 MiB, two of the largest frames. One more frame ends it."
	^ 33554432
]

{ #category : #sending }
TesseraChannelLink >> send: someBytes [
	"Send someBytes behind whatever waits: what the connection does not take now goes out in my owner's next passes (flushAt:). NetError where the connection ended, or where more would wait than waitingMaximum."
	| sent |
	waitingSize + someBytes size > self class waitingMaximum ifTrue: [ ^ NetError signal: 'the peer leaves more waiting than a link holds' ].
	self passed: self isInitiator.
	sent := waitingSize = 0
		ifTrue: [ socket tesseraWrite: someBytes within: self class patienceMillis ]
		ifFalse: [ 0 ].
	sent + 1 to: someBytes size by: 262144 do: [ :start |
		waiting addLast: (someBytes copyFrom: start to: (start + 262143 min: someBytes size)) ].
	waitingSize := waitingSize + someBytes size - sent
]

{ #category : #sending }
TesseraChannelLink >> flushAt: aReading [
	"Send what waits as far as the connection takes it now, the monotonic timer reading aReading. NetError where the connection ended, or where it has taken nothing for stallMicros."
	waitingSize = 0 ifTrue: [ ^ self ].
	movedAt isNil ifTrue: [ movedAt := aReading ].
	[ waiting isEmpty ] whileFalse: [ | piece sent |
		piece := waiting removeFirst.
		sent := socket tesseraWrite: piece within: 0.
		sent > 0 ifTrue: [
			movedAt := aReading.
			waitingSize := waitingSize - sent ].
		sent = piece size ifFalse: [
			waiting addFirst: (piece copyFrom: sent + 1 to: piece size).
			aReading - movedAt >= self class stallMicros ifTrue: [ ^ NetError signal: 'the peer took nothing for ' , (self class stallMicros // 1000) printString , ' ms' ].
			^ self ] ].
	movedAt := nil
]

{ #category : #opening }
TesseraChannelLink >> deadline [
	"The reading at which an opening that is not done ends (isLateAt:)."
	^ deadline
]

{ #category : #sending }
TesseraChannelLink >> hasWaiting [
	"Whether something of mine waits for the peer to take it."
	^ waitingSize > 0
]

{ #category : #sending }
TesseraChannelLink >> isCrowded [
	"Whether so much waits that nothing should be added that can be left out (crowdedBytes)."
	^ waitingSize >= self class crowdedBytes
]

{ #category : #sending }
TesseraChannelLink >> restAtMost: milliseconds [
	"Send what waits, then rest until my connection has something, at most milliseconds, and only a moment while something waits still. For a client with nothing else to do."
	self flushAt: SystemClock monotonicMillis * 1000.
	NetSocket readyAmong: { socket } timeoutMillis: (self hasWaiting ifTrue: [ milliseconds min: 5 ] ifFalse: [ milliseconds ])
]

{ #category : #opening }
TesseraChannelLink >> leaveAt: aReading [
	"I answered a request to certify a key, which is all that such a connection carries (§6.5.3, 'What enrollment does not open'). The asker ends it once it has the answer: close at its end, at anything more it sends, and at the opening deadline. Closed at once, I could cut the answer short where the connection has not taken all of it."
	((self isLateAt: aReading) or: [ (self tesseraPull: 1) ~= #none ]) ifTrue: [ self close ].
	^ nil
]

{ #category : #bounds }
TesseraChannelLink class >> lookMicros [
	"The shortest time between two looks at a link's silence (lookAt:), and how long the accepting side leaves a message without anything written before it gives a sign: 1 s."
	^ 1000000
]

{ #category : #bounds }
TesseraChannelLink class >> silenceMicros [
	"How long the side that made a connection waits, once it wrote, for anything at all to come before the link ends: 10 s, as long as a peer may take nothing (stallMicros)."
	^ 10000000
]

{ #category : #silence }
TesseraChannelLink >> lookAt: aReading [
	"One look at my silence, the monotonic timer reading aReading; one that comes sooner than lookMicros after the last does nothing. Where the making side's words stand unanswered (passed:), the accepting side gives its sign at the second look that finds them so, and the making side signals a NetError once silenceMicros of looks have followed its first. While I am crowded the making side counts none: its owner does not read then, so that a sign may lie there unread, and a peer that is gone takes nothing, which flushAt: finds."
	(self isOpen and: [ aReading >= lookDueAt ]) ifFalse: [ ^ self ].
	lookDueAt := aReading + self class lookMicros.
	idle := idle + 1.
	unanswered ifFalse: [ ^ self ].
	looks := looks + 1.
	self isInitiator ifFalse: [
		looks > 1 ifTrue: [ self send: TesseraFrames sign ].
		^ self ].
	self isCrowded ifTrue: [ looks := 0. ^ self ].
	looks > (self class silenceMicros // self class lookMicros) ifTrue: [ ^ NetError signal: 'the peer was silent for ' , (self class silenceMicros // 1000) printString , ' ms' ]
]

{ #category : #silence }
TesseraChannelLink >> passed: isMakers [
	"Bytes passed on my connection, isMakers where the side that made it wrote them. Its words stand unanswered from the first of them until anything comes back; what it says further meanwhile changes nothing."
	isMakers ifTrue: [ idle := 0 ].
	(isMakers and: [ unanswered ]) ifTrue: [ ^ self ].
	unanswered := isMakers.
	looks := 0
]

{ #category : #silence }
TesseraChannelLink >> isIdleFor: someMicros [
	"Whether the side that made the connection said nothing in the last someMicros of my looks (lookAt:). What the other side writes does not count: on a path that forgot the connection it would go on writing for ever."
	^ idle * self class lookMicros >= someMicros
]
