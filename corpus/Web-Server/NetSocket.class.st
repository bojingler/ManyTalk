"A TCP connection accepted by a NetListener, or made by connectToPort:timeoutMillis: to a port of 127.0.0.1, identified by the small integer handle mt-net hands out. Reads are buffered so readUntilDoubleCrlf:timeout: (the HTTP head) and next:timeout: (bodies and WebSocket frames) can be mixed freely. The buffer is a ByteBuffer, made at the first read, whose bytes position to limit are read and not yet consumed: a chunk is copied once behind them, the buffer sliding them to its front or doubling when the chunk does not fit, and a count longer than a chunk beyond what is buffered is read in chunks kept as they arrive and copied once into one ByteBuffer of that count when the last has arrived, so that a read costs time in proportion to its length (the re-check of slice WS-MC3, m8: a copy of the whole buffer per 4 KiB chunk made a 1 MiB body take minutes) and holds memory in proportion to what has arrived, never to what a peer declared (the review of slice WS-MC3b, m1). poll: asks whether input is waiting without consuming it (a read of at most the given time, which parks the calling process, ADR-011 B.3), which is how a connection task serves its transcript queue between messages and how the acceptor's turn stays short; a write either sends everything or signals NetError. Timeouts are milliseconds, nil waits indefinitely. Every primitive is described in PRIMITIVES.md; a failed primitive falls through to the method body, which signals NetError.

Since slice WS-MV3b (its review's M1) a handle is held by the process that opened, accepted or connected it — an actor's every turn as the actor — and the host refuses every net primitive on it from any other process before effect. handOver: answers a key that passes the handle on (netHandOver), and claim:key: makes the calling process its holder (netClaim), the key spent: the capability is the key, given only to the process meant to take the handle.

For TESSERA (ADR-T01 F row H4; slice tessera-hood-connect) connectToPort:timeoutMillis: makes an outgoing connection (netConnect) to 127.0.0.1, under the rule that binds a listener to loopback (ADR-008). The socket it answers is the one an accepted connection is — read, written, shut down, closed, handed over alike — and the connecting process holds it. A connection refused (nothing listens on the port) or not made in time answers nil, not an error: a peer that is down is normal, and the caller tries again.

A port must be granted (TESSERA's decision T32; slice tessera-hood-grant): the image connects to a port one of its own open listeners is bound to — whichever of its processes bound it, from netListen until close — and to the ports granted when its process started, manytalk run --connect <port> (repeatable: a node's peers, a caller's server). Every other port, another program's included, signals NetError before any attempt, naming the rule; never nil, which says try again. Other commands, manytalk test among them, grant no port.

For TESSERA too (ADR-T01 F row H8; slice tessera-carrier; TESSERA §6.5.4) secureAs: makes a connection carry its bytes through TLS 1.3 from its first byte on: isSecured is true once the handshake is over, and from then on the socket is read and written as before. The handshake never blocks a process: it goes on with every message that reads, writes, asks isSecured or waits in readyAmong:timeoutMillis:. The carrier keeps strangers from reading and changing what passes and proves nothing about who the peer is; exporterFor: answers the 48 bytes both ends share and no other connection has, over which the peers prove themselves. A handshake that fails, a changed record or a connection that ends without the peer's word signals NetError, then and at every later message but close.

And there (ADR-T01 F row H7) one process waits for many connections at once, readyAmong:timeoutMillis:, and opened gives a connection's pending place back (NetListener >> pendingPlaces:deadlineMillis:).

And (TESSERA's decision T70; slice tessera-network) connectToAddress:port:timeoutMillis: reaches another machine, where manytalk run --connect granted its address and port. A connection beyond loopback, made or accepted, carries nothing before it is secured: a read, a write or a shutdown before that fails and closes it, the peer having received nothing. beginConnectToPort:timeoutMillis: and beginConnectToAddress:port:timeoutMillis: answer a socket at once, before its connection is made (netConnectBegin), for a loop that keeps connections to several machines and can wait for none: it may be secured at once, readyAmong:timeoutMillis: reports it when its handshake is over — or, not secured, when it is made —, and when it was refused or not made in its time, which wasNotMade tells from any other end.

And there (ADR-T01 F row H18) descriptorLimit answers how many descriptors the process may have open, so that a server takes no more connections than it has places for beside its own files."
Class {
	#name : #NetSocket,
	#superclass : #IdentityObject,
	#instVars : [ 'handle', 'buffer', 'position', 'limit', 'open' ],
	#category : 'Web-Server'
}

{ #category : #holding }
NetSocket class >> primHandOver: aHandle [
	"A fresh key that passes aHandle on to the process that claims it (slice WS-MV3b): only the handle's holder gets one."
	<primitive: #netHandOver>
	^ NetError signal: 'cannot hand the socket handle over: it is not this process''s'
]

{ #category : #holding }
NetSocket class >> primClaim: aHandle key: aKey [
	"Hold aHandle from now on, presenting the key its holder handed out (slice WS-MV3b); the key is spent."
	<primitive: #netClaim>
	^ NetError signal: 'cannot claim the socket handle: the key does not hand it over'
]

{ #category : #holding }
NetSocket class >> handOver: aHandleOrNil [
	"The key that passes aHandleOrNil on (primHandOver:), or nil — no handle, or one this process does not hold (a test's handle no socket answers to) —, so that the receiver claims nothing."
	aHandleOrNil isInteger ifFalse: [ ^ nil ].
	^ [ (self primHandOver: aHandleOrNil) asString ] on: NetError do: [ :error | error return: nil ]
]

{ #category : #holding }
NetSocket class >> claim: aHandleOrNil key: aKeyOrNil [
	"Hold aHandleOrNil with the key its holder handed out (primClaim:key:); nothing without a key. Answers whether it was claimed: a refused claim leaves the handle its holder's, and this process's every use of it fails."
	(aHandleOrNil isInteger and: [ aKeyOrNil isKindOf: String ]) ifFalse: [ ^ false ].
	^ [ self primClaim: aHandleOrNil key: aKeyOrNil utf8Encoded. true ] on: NetError do: [ :error | error return: false ]
]

{ #category : #'instance creation' }
NetSocket class >> connectToPort: aPort timeoutMillis: millisecondsOrNil [
	"A NetSocket connected to 127.0.0.1 at aPort (1 to 65535), held by the calling process, or nil when the connection is refused — nothing listens there — or is not made within millisecondsOrNil (nil leaves the limit to the operating system); a peer that is down is normal, and the caller tries again (ADR-T01 F row H4). aPort must be granted (T32): a port one of this process's open listeners is bound to, or one granted when it started (manytalk run --connect <port>). Any other failure — a port not granted, a port out of range, a timeout that is no SmallInteger of at least 0, no descriptor left — signals NetError. External effect: inside a transaction the effect gate refuses it before any effect."
	| handle |
	handle := self primConnect: aPort timeout: millisecondsOrNil.
	handle isNil ifTrue: [ ^ nil ].
	^ self onHandle: handle
]

{ #category : #primitives }
NetSocket class >> primConnect: aPort timeout: milliseconds [
	"An outgoing connection to 127.0.0.1 at aPort: its handle, or nil when refused or not made in time (netConnect; ADR-T01 F row H4). The primitive fails before any attempt for a port outside 1 to 65535, for a timeout that is neither nil nor a SmallInteger of at least 0, and for a port that is not granted (T32): none of this process's open listeners is bound to it, and manytalk run --connect did not grant it. The host's reason does not reach the image (PRIMITIVES.md, Failure), so the body names the argument it finds wrong, else the rule."
	<primitive: #netConnect>
	((aPort isKindOf: SmallInteger) and: [ aPort between: 1 and: 65535 ])
		ifFalse: [ ^ NetError signal: 'cannot connect: the port must be a SmallInteger from 1 to 65535' ].
	(milliseconds isNil or: [ (milliseconds isKindOf: SmallInteger) and: [ milliseconds >= 0 ] ])
		ifFalse: [ ^ NetError signal: 'cannot connect: the timeout must be nil or a SmallInteger of at least 0' ].
	^ NetError signal: 'cannot connect to 127.0.0.1 port ', aPort printString, ': not granted (a process connects only to the ports its own open listeners are bound to and to those granted when it starts: manytalk run --connect ', aPort printString, '), or no descriptor was left'
]

{ #category : #'instance creation' }
NetSocket class >> connectToAddress: aString port: aPort timeoutMillis: millisecondsOrNil [
	"As connectToPort:timeoutMillis: to the address aString, a literal IPv4 or IPv6 one without brackets, '192.0.2.7' or '2001:db8::7'; manytalk run --connect must name it with aPort (TESSERA's decision T70). The connection must be secured before a byte passes, unless the address is loopback's. External effect."
	| handle |
	handle := self primConnect: aString port: aPort timeout: millisecondsOrNil.
	handle isNil ifTrue: [ ^ nil ].
	^ self onHandle: handle
]

{ #category : #'instance creation' }
NetSocket class >> beginConnectToPort: aPort timeoutMillis: millisecondsOrNil [
	"A NetSocket whose connection to 127.0.0.1 at aPort begins now and is made within millisecondsOrNil or not at all (my class comment); nothing is waited for. NetError where the port is not granted, as connectToPort:timeoutMillis:. External effect."
	^ self beginConnectToAddress: '127.0.0.1' port: aPort timeoutMillis: millisecondsOrNil
]

{ #category : #'instance creation' }
NetSocket class >> beginConnectToAddress: aString port: aPort timeoutMillis: millisecondsOrNil [
	"As beginConnectToPort:timeoutMillis: to the address aString, granted as connectToAddress:port:timeoutMillis: needs it. External effect."
	^ self onHandle: (self primBeginConnect: aString port: aPort timeout: millisecondsOrNil)
]

{ #category : #primitives }
NetSocket class >> primConnect: aString port: aPort timeout: milliseconds [
	"As primConnect:timeout: to the address aString (netConnect with three arguments)."
	<primitive: #netConnect>
	^ NetError signal: 'cannot connect to ', aString printString, ' port ', aPort printString, ': ', self connectRefusal
]

{ #category : #primitives }
NetSocket class >> primBeginConnect: aString port: aPort timeout: milliseconds [
	"The handle of a connection to aString at aPort that begins now (netConnectBegin; ADR-T01 F row H4's amendment)."
	<primitive: #netConnectBegin>
	^ NetError signal: 'cannot begin a connection to ', aString printString, ' port ', aPort printString, ': ', self connectRefusal, ', or 64 connections are being made already'
]

{ #category : #private }
NetSocket class >> connectRefusal [
	"What a primitive that connects to an address may have found wrong: the host's reason does not reach the image."
	^ 'not a literal address, a port from 1 to 65535 and a timeout of nil or at least 0; not granted (manytalk run --connect <address>:<port> grants one, and an own open listener its loopback port); or no descriptor was left'
]

{ #category : #'instance creation' }
NetSocket class >> onHandle: aHandle [
	^ self basicNew setHandle: aHandle
]

{ #category : #accessing }
NetSocket class >> readChunkSize [
	^ 4096
]

{ #category : #accessing }
NetSocket class >> longReadChunkSize [
	"The most bytes one read of a long count asks for (next:timeout:): netRead takes up to 1 MiB and allocates what it is asked for."
	^ 65536
]

{ #category : #accessing }
NetSocket class >> writeTimeoutMillis [
	^ 30000
]

{ #category : #primitives }
NetSocket class >> primRead: aHandle max: count timeout: milliseconds [
	<primitive: #netRead>
	^ NetError signal: 'read failed on connection ', aHandle printString
]

{ #category : #primitives }
NetSocket class >> primWrite: aHandle bytes: aByteArray timeout: milliseconds [
	<primitive: #netWrite>
	^ NetError signal: 'write failed on connection ', aHandle printString
]

{ #category : #primitives }
NetSocket class >> primShutdown: aHandle [
	<primitive: #netShutdown>
	^ NetError signal: 'shutdown failed on connection ', aHandle printString
]

{ #category : #primitives }
NetSocket class >> primClose: aHandle [
	<primitive: #netClose>
	^ NetError signal: 'cannot close handle ', aHandle printString
]

{ #category : #primitives }
NetSocket class >> primSecure: aHandle as: aSymbol [
	<primitive: #netSecure>
	^ NetError signal: 'cannot secure connection ', aHandle printString, ' as ', aSymbol printString, ': the role is #initiator or #responder, and a connection is secured once, before a byte of it is read or written'
]

{ #category : #primitives }
NetSocket class >> primCarrier: aHandle [
	"nil while the handshake of the connection's carrier runs, 1 once it is over, 0 for a connection without a carrier, 2 for one that was begun and not made."
	<primitive: #netCarrier>
	^ NetError signal: 'the secure carrier of connection ', aHandle printString, ' failed, or the connection is closed'
]

{ #category : #primitives }
NetSocket class >> primExporter: aHandle context: aByteArray [
	<primitive: #netExporter>
	^ NetError signal: 'no binding of connection ', aHandle printString, ': it is not secured, its handshake is not over or its carrier failed, or the context is not 48 bytes'
]

{ #category : #primitives }
NetSocket class >> primRekey: aHandle [
	<primitive: #netRekey>
	^ NetError signal: 'cannot change the keys of connection ', aHandle printString, ': it is not secured, or its handshake is not over or its carrier failed'
]

{ #category : #primitives }
NetSocket class >> primOpened: aHandle [
	<primitive: #netOpened>
	^ NetError signal: 'connection ', aHandle printString, ' is closed: it did not open before its deadline'
]

{ #category : #primitives }
NetSocket class >> primReady: anArray timeout: milliseconds [
	"The places from 0 of the handles of anArray that have something, two bytes each, the higher first."
	<primitive: #netReady>
	^ NetError signal: 'cannot wait for ', anArray size printString, ' connections: at most 1200, each held by this process, for nil or a number of milliseconds'
]

{ #category : #limits }
NetSocket class >> descriptorLimit [
	"How many descriptors, files and connections together, this process may have open at a time: the soft limit (ulimit -n). nil where there is none, as on Windows, and where it cannot be read: that takes a descriptor itself, so ask before connections have them all."
	<primitive: #netDescriptorLimit>
	^ self error: 'the limit on open descriptors is unavailable'
]

{ #category : #waiting }
NetSocket class >> readyAmong: someConnections timeoutMillis: millisecondsOrNil [
	"Those of someConnections, a sequence of NetSockets and NetListeners, that have something now, in its order, waiting at most millisecondsOrNil (nil without limit, 0 only looks) for the first; empty when none had. A socket has something when a read would answer at once — bytes, the end, a failure — or when its handshake is over and nobody has asked isSecured since, and one that was begun when it was not made, or was made and is not to be secured; a listener when a connection waits to be accepted and a pending place is free. What a socket has read already and keeps (available) is not looked at: use that up first. One wait, whatever the number, at most 1200 (netReady; ADR-T01 F row H7). External effect."
	| handles places |
	handles := Array new: someConnections size.
	1 to: handles size do: [ :index | handles at: index put: (someConnections at: index) handle ].
	places := self primReady: handles timeout: millisecondsOrNil.
	^ (1 to: places size // 2) collect: [ :index | someConnections at: (places at: index * 2 - 1) * 256 + (places at: index * 2) + 1 ]
]

{ #category : #initialization }
NetSocket >> setHandle: aHandle [
	handle := aHandle.
	buffer := nil.
	position := 1.
	limit := 0.
	open := true
]

{ #category : #accessing }
NetSocket >> handle [
	^ handle
]

{ #category : #testing }
NetSocket >> isOpen [
	^ open
]

{ #category : #private }
NetSocket >> available [
	"Buffered bytes not yet consumed."
	^ limit - position + 1
]

{ #category : #private }
NetSocket >> fill: milliseconds [
	"Read one more chunk behind the unconsumed bytes; false at end of file. A timeout is a NetError."
	| chunk |
	open ifFalse: [ ^ NetError signal: 'the connection is closed' ].
	chunk := self class primRead: handle max: self class readChunkSize timeout: milliseconds.
	chunk isNil ifTrue: [ ^ NetError signal: 'timed out waiting for the peer' ].
	chunk size = 0 ifTrue: [ ^ false ].
	self append: chunk.
	^ true
]

{ #category : #private }
NetSocket >> append: aByteArray [
	"Copy aByteArray once behind the unconsumed bytes, making room first when it does not fit. The buffer is made at the first read, so that a socket the listener accepts only to hand its handle on allocates none."
	| count |
	count := aByteArray size.
	buffer isNil ifTrue: [ buffer := ByteBuffer new: (self class readChunkSize max: count) ].
	self available = 0 ifTrue: [
		position := 1.
		limit := 0 ].
	limit + count > buffer size ifTrue: [ self makeRoomFor: count ].
	buffer replaceFrom: limit + 1 to: limit + count with: aByteArray startingAt: 1.
	limit := limit + count
]

{ #category : #private }
NetSocket >> makeRoomFor: count [
	"Room for count more bytes behind the unconsumed ones: these slide to the front of the buffer when they and count take at most half of it, else they move into a buffer twice as large, or as large as they and count need. Either way every byte read is copied a bounded number of times on average (the re-check of slice WS-MC3, m8)."
	| kept |
	kept := self available.
	(kept + count) * 2 <= buffer size
		ifTrue: [ buffer replaceFrom: 1 to: kept with: buffer startingAt: position ]
		ifFalse: [ | larger |
			larger := ByteBuffer new: (buffer size * 2 max: kept + count).
			larger replaceFrom: 1 to: kept with: buffer startingAt: position.
			buffer := larger ].
	position := 1.
	limit := kept
]

{ #category : #private }
NetSocket >> take: count [
	"The next count buffered bytes as a ByteArray, consumed."
	| bytes |
	count = 0 ifTrue: [ ^ #[] ].
	bytes := buffer byteArrayFrom: position to: position + count - 1.
	position := position + count.
	^ bytes
]

{ #category : #reading }
NetSocket >> poll: milliseconds [
	"Whether input is waiting: true when bytes are buffered, when bytes arrive within milliseconds (they are buffered for the next read), or when the peer has closed the connection (the next read then finds end of file); false when the time passes without input. External effect; a timeout is never an error."
	| chunk |
	self available > 0 ifTrue: [ ^ true ].
	open ifFalse: [ ^ true ].
	chunk := self class primRead: handle max: self class readChunkSize timeout: milliseconds.
	chunk isNil ifTrue: [ ^ false ].
	chunk size = 0 ifTrue: [ ^ true ].
	self append: chunk.
	^ true
]

{ #category : #reading }
NetSocket >> hasClosedWithin: milliseconds [
	"Whether the peer has closed the connection, waiting at most milliseconds for its end (ADR-035 C.5: a client's closing of its response stream is its request's cancellation; slice WS-MC3): true at the end of the input or a failed read, false when the time passes; bytes the peer sends meanwhile — after a request read whole there are none to be read — are dropped, so that a peer that keeps sending never answers at once. External effect; a timeout is never an error."
	| chunk |
	open ifFalse: [ ^ true ].
	position := 1.
	limit := 0.
	chunk := [ self class primRead: handle max: self class readChunkSize timeout: milliseconds ] on: NetError do: [ :error | error return: #[] ].
	chunk isNil ifTrue: [ ^ false ].
	^ chunk size = 0
]

{ #category : #reading }
NetSocket >> next: count timeout: milliseconds [
	"Exactly count bytes; a NetError if the connection closes or the timeout passes first. A count longer than a chunk beyond what is buffered — a body, a WebSocket payload — is read by readLong:timeout:, whose memory follows what has arrived."
	count - self available > self class readChunkSize ifTrue: [ ^ self readLong: count timeout: milliseconds ].
	[ self available < count ] whileTrue: [
		(self fill: milliseconds) ifFalse: [ ^ NetError signal: 'connection closed before ', count printString, ' bytes arrived' ] ].
	^ self take: count
]

{ #category : #private }
NetSocket >> readLong: count timeout: milliseconds [
	"Exactly count bytes, more than are buffered: the buffered bytes, then chunks of at most longReadChunkSize read straight from the connection — never more than count bytes in all, so nothing is left to buffer —, kept as they arrive and copied once into one ByteBuffer of count bytes when the last has arrived (one chunk that holds them all is answered as it is). The read costs time in proportion to count (the re-check of slice WS-MC3, m8) and holds memory in proportion to what has arrived, never to what the peer declared (the review of slice WS-MC3b, m1: a buffer of count bytes made before any arrived let a WebSocket frame that declares 16 MiB and sends nothing hold 16 MiB while its read waits). A NetError if the connection closes or the timeout passes first."
	| chunks var filled result var at |
	open ifFalse: [ ^ NetError signal: 'the connection is closed' ].
	chunks := OrderedCollection new.
	filled := self available.
	filled > 0 ifTrue: [ chunks add: (self take: filled) ].
	position := 1.
	limit := 0.
	[ filled < count ] whileTrue: [ | chunk |
		chunk := self class primRead: handle max: (count - filled min: self class longReadChunkSize) timeout: milliseconds.
		chunk isNil ifTrue: [ ^ NetError signal: 'timed out waiting for the peer' ].
		chunk size = 0 ifTrue: [ ^ NetError signal: 'connection closed before ', count printString, ' bytes arrived' ].
		chunks add: chunk.
		filled := filled + chunk size ].
	chunks size = 1 ifTrue: [ ^ chunks first ].
	result := ByteBuffer new: count.
	at := 0.
	chunks do: [ :chunk |
		result replaceFrom: at + 1 to: at + chunk size with: chunk startingAt: 1.
		at := at + chunk size ].
	^ result asByteArray
]

{ #category : #reading }
NetSocket >> readUntilDoubleCrlf: maxBytes timeout: milliseconds [
	"The bytes before the first CR LF CR LF, consuming the terminator too; nil when the connection closes first; a NetError when maxBytes arrive without a terminator."
	| var scanned |
	scanned := 0.
	[ true ] whileTrue: [ | index |
		index := self indexOfDoubleCrlfFrom: position + scanned.
		index > 0 ifTrue: [ | head |
			head := self take: index - position.
			position := index + 4.
			^ head ].
		self available >= maxBytes ifTrue: [ ^ NetError signal: 'request head larger than ', maxBytes printString, ' bytes' ].
		scanned := (self available - 3) max: 0.
		(self fill: milliseconds) ifFalse: [ ^ nil ] ]
]

{ #category : #private }
NetSocket >> indexOfDoubleCrlfFrom: start [
	"The index of the first CR LF CR LF among the unconsumed bytes from start on, or 0."
	start to: limit - 3 do: [:index |
		((buffer at: index) = 13 and: [ (buffer at: index + 1) = 10 and: [ (buffer at: index + 2) = 13 and: [ (buffer at: index + 3) = 10 ] ] ])
			ifTrue: [ ^ index ]].
	^ 0
]

{ #category : #writing }
NetSocket >> write: aByteArray [
	"Send all of aByteArray; a NetError if the peer does not take it within the write timeout."
	| written |
	open ifFalse: [ ^ NetError signal: 'the connection is closed' ].
	aByteArray size = 0 ifTrue: [ ^ self ].
	written := self class primWrite: handle bytes: aByteArray timeout: self class writeTimeoutMillis.
	written = aByteArray size ifFalse: [ ^ NetError signal: 'the peer took only ', written printString, ' of ', aByteArray size printString, ' bytes' ]
]

{ #category : #securing }
NetSocket >> secureAs: aSymbol [
	"From now on every byte of the connection goes through TLS 1.3, this side its #initiator — the one that connected — or its #responder; answers at once, the handshake begun (netSecure; ADR-T01 F row H8). NetError once a byte was read or written, and a second time."
	open ifFalse: [ ^ NetError signal: 'the connection is closed' ].
	self class primSecure: handle as: aSymbol
]

{ #category : #securing }
NetSocket >> isSecured [
	"Whether the connection is secured and its handshake over, taking the handshake as far as what has arrived allows, without waiting; NetError when it failed, and for a connection that was begun and not made."
	| state |
	open ifFalse: [ ^ NetError signal: 'the connection is closed' ].
	state := self class primCarrier: handle.
	state = 2 ifTrue: [ ^ NetError signal: 'the connection was refused, or not made in its time' ].
	^ state = 1
]

{ #category : #testing }
NetSocket >> wasNotMade [
	"Whether I was begun (beginConnectToAddress:port:timeoutMillis:) and my connection was refused, or not made in its time: a peer that is down is normal, as connectToPort:timeoutMillis: answers nil for it. false while it is being made, and once closed."
	open ifFalse: [ ^ false ].
	^ [ (self class primCarrier: handle) = 2 ] on: NetError do: [ :error | error return: false ]
]

{ #category : #securing }
NetSocket >> exporterFor: aContext [
	"The connection's binding for aContext, 48 bytes for 48 bytes: the same at both its ends, at every time, and at no other connection (netExporter; TESSERA edition 18, R9.4). NetError before the handshake is over."
	open ifFalse: [ ^ NetError signal: 'the connection is closed' ].
	^ self class primExporter: handle context: aContext
]

{ #category : #securing }
NetSocket >> rekey [
	"Change the keys of both directions, which the carrier does by itself every 2^24 records. It says nothing about who the peer is (TESSERA §6.5.4, 'Rekeying is not renewal')."
	open ifFalse: [ ^ NetError signal: 'the connection is closed' ].
	self class primRekey: handle
]

{ #category : #lifecycle }
NetSocket >> opened [
	"The connection has opened: give its pending place back, if it holds one, and with it its deadline (NetListener >> pendingPlaces:deadlineMillis:). NetError when the deadline was first."
	open ifFalse: [ ^ NetError signal: 'the connection is closed' ].
	self class primOpened: handle
]

{ #category : #lifecycle }
NetSocket >> shutdown [
	"Close the sending direction so the peer reads end of file; harmless if the peer is already gone."
	open ifFalse: [ ^ self ].
	[ self class primShutdown: handle ] on: NetError do: [:ex | nil ]
]

{ #category : #lifecycle }
NetSocket >> close [
	open ifFalse: [ ^ self ].
	open := false.
	[ self class primClose: handle ] on: NetError do: [:ex | nil ]
]
