"Secured connections, one wait for many connections, and pending places (ADR-T01 F rows H7 and H8; slice tessera-carrier; TESSERA §6.5.4) over the loopback network, both ends in this image. secureAs: makes the two ends of a connection an initiator and a responder of TLS 1.3, whose handshake goes on with every message to either; then bytes go both ways as before, both ends answer the same 48 bytes for a context, and either may change the keys. A connection is secured once and before a byte of it, and a peer that speaks something else fails the connection for good. NetSocket class >> readyAmong:timeoutMillis: answers which of several sockets and listeners have something. A listener's pending places are one test, since their rule is the process's: a place is given back by opened and by close, no connection is accepted while none is free, and the deadline closes a connection that did not open. What passes on the wire, and a peer that stops, dribbles or cuts the connection off, is mt-net's and mt-trust's own tests' (crates/mt-net/tests/carrier.rs, crates/mt-trust/src/carrier/sockets.rs)."
Class {
	#name : #NetSecureTest,
	#superclass : #TestCase,
	#category : 'Web-Server'
}

{ #category : #support }
NetSecureTest >> patience [
	"How long a step that succeeds at once on loopback may take before the test fails, in milliseconds."
	^ 5000
]

{ #category : #support }
NetSecureTest >> connectionDo: aBlock [
	"Evaluate aBlock with a connection's connecting socket and its accepted one, closed afterwards whatever happens, with their listener."
	| listener var client var server |
	listener := NetListener on: 0.
	^ [ client := NetSocket connectToPort: listener port timeoutMillis: self patience.
	  self deny: client isNil.
	  server := listener acceptTimeout: self patience.
	  self deny: server isNil.
	  aBlock value: client value: server ] ensure: [
		client isNil ifFalse: [ client close ].
		server isNil ifFalse: [ server close ].
		listener close ]
]

{ #category : #support }
NetSecureTest >> secure: client with: server [
	client secureAs: #initiator.
	server secureAs: #responder.
	self takeToItsEndTheHandshakeOf: client with: server
]

{ #category : #support }
NetSecureTest >> takeToItsEndTheHandshakeOf: client with: server [
	"Each asked in turn, and waited for together. Both ends are this process's, so neither may wait for the other: a
	write before the handshake is over waits for an answer that only a message to the other end sends."
	| var first var second var turns |
	turns := 0.
	[ first := client isSecured.
	second := server isSecured.
	first and: [ second ] ] whileFalse: [
		turns := turns + 1.
		self assert: turns < 1000.
		NetSocket readyAmong: { client. server } timeoutMillis: 10 ]
]

{ #category : #support }
NetSecureTest >> securedDo: aBlock [
	self connectionDo: [ :client :server |
		self secure: client with: server.
		aBlock value: client value: server ]
]

{ #category : #tests }
NetSecureTest >> testBytesGoBothWaysOnceTheHandshakeIsOver [
	"Neither end is secured before both have spoken; then a message and an answer pass, and one of many records comes back whole. The end the closing side speaks is the other's end of file."
	self connectionDo: [ :client :server | | buffer long |
		self deny: client isSecured.
		client secureAs: #initiator.
		self deny: client isSecured.
		self should: [ client exporterFor: (ByteArray new: 48) ] raise: NetError.
		self should: [ client rekey ] raise: NetError.
		self should: [ client secureAs: #initiator ] raise: NetError.
		server secureAs: #responder.
		self takeToItsEndTheHandshakeOf: client with: server.
		client write: 'ping' utf8Encoded.
		self assert: (server next: 4 timeout: self patience) equals: 'ping' utf8Encoded.
		server write: 'pong' utf8Encoded.
		self assert: (client next: 4 timeout: self patience) equals: 'pong' utf8Encoded.
		self assert: client isSecured.
		self assert: server isSecured.
		buffer := ByteBuffer new: 40000.
		1 to: 40000 by: 1000 do: [ :index | buffer at: index put: index \\ 251 ].
		long := buffer asByteArray.
		client write: long.
		self assert: (server next: 40000 timeout: self patience) equals: long.
		client close.
		self assert: (server poll: self patience).
		self assert: (server poll: 0).
		self assert: (server hasClosedWithin: self patience) ]
]

{ #category : #tests }
NetSecureTest >> testAClientsWriteWaitsForNoOne [
	"A write before the handshake is over takes the handshake with it: here the other end is another process, which answers as soon as it is secured."
	self connectionDo: [ :client :server | | key handle served |
		handle := server handle.
		key := NetSocket handOver: handle.
		served := Task execute: [
			(NetSocket claim: handle key: key) ifFalse: [ #unclaimed ] ifTrue: [ | socket |
				socket := NetSocket onHandle: handle.
				socket secureAs: #responder.
				socket write: (socket next: 3 timeout: 5000).
				#served ] ].
		client secureAs: #initiator.
		client write: #[1 2 3].
		self assert: (client next: 3 timeout: self patience) equals: #[1 2 3].
		self assert: served value equals: #served ]
]

{ #category : #tests }
NetSecureTest >> testBothEndsShareABindingAndNoOtherConnectionDoes [
	| context other var one var another |
	context := ByteArray withAll: (1 to: 48).
	other := ByteArray withAll: (2 to: 49).
	self securedDo: [ :client :server |
		one := client exporterFor: context.
		self assert: one size equals: 48.
		self assert: (server exporterFor: context) equals: one.
		self assert: (client exporterFor: context) equals: one.
		self deny: (client exporterFor: other) = one.
		self should: [ client exporterFor: #[1 2 3] ] raise: NetError ].
	self securedDo: [ :client :server | another := server exporterFor: context ].
	self deny: another = one
]

{ #category : #tests }
NetSecureTest >> testEitherEndChangesTheKeysInTraffic [
	self securedDo: [ :client :server |
		1 to: 5 do: [ :round | | bytes |
			bytes := ByteArray withAll: (round to: round + 99).
			client write: bytes.
			client rekey.
			client write: bytes.
			self assert: (server next: 200 timeout: self patience) equals: bytes , bytes.
			server rekey.
			server write: bytes.
			self assert: (client next: 100 timeout: self patience) equals: bytes ] ]
]

{ #category : #tests }
NetSecureTest >> testAConnectionIsSecuredBeforeAnyByte [
	"A connection either side of which has written or read is not secured any more, nor one as anything but the two roles."
	self connectionDo: [ :client :server |
		self should: [ client secureAs: #witness ] raise: NetError.
		client write: #[1].
		self should: [ client secureAs: #initiator ] raise: NetError.
		self assert: (server next: 1 timeout: self patience) equals: #[1].
		self should: [ server secureAs: #responder ] raise: NetError.
		self deny: client isSecured.
		self should: [ client exporterFor: (ByteArray new: 48) ] raise: NetError ]
]

{ #category : #tests }
NetSecureTest >> testAPeerThatSpeaksSomethingElseFailsTheConnection [
	"The failure is every later message's answer but close's; nothing the peer sent is given out."
	self connectionDo: [ :client :server |
		server secureAs: #responder.
		client write: ('GET / HTTP/1.1' , String cr , String cr) utf8Encoded.
		self assert: (NetSocket readyAmong: { server } timeoutMillis: self patience) size equals: 1.
		self should: [ server isSecured ] raise: NetError.
		self should: [ server next: 1 timeout: self patience ] raise: NetError.
		self should: [ server write: #[1] ] raise: NetError.
		self should: [ server exporterFor: (ByteArray new: 48) ] raise: NetError.
		server close ]
]

{ #category : #tests }
NetSecureTest >> testOneWaitTellsWhichOfManyHaveSomething [
	"Sockets, plain and secured, and a listener: none has anything, then the ones that do are answered in the order given."
	| listener |
	listener := NetListener on: 0.
	[ self securedDo: [ :client :server |
		self connectionDo: [ :plainClient :plainServer | | all late |
			all := { listener. server. plainServer. client }.
			self assert: (NetSocket readyAmong: all timeoutMillis: 0) isEmpty.
			self assert: (NetSocket readyAmong: #() timeoutMillis: 0) isEmpty.
			plainClient write: #[1].
			self assert: (NetSocket readyAmong: all timeoutMillis: self patience) first == plainServer.
			client write: #[2].
			late := NetSocket connectToPort: listener port timeoutMillis: self patience.
			[ | var ready var turns |
				turns := 0.
				[ ready := NetSocket readyAmong: all timeoutMillis: self patience.
				ready size = 3 ] whileFalse: [
					turns := turns + 1.
					self assert: turns < 1000.
					SystemClock sleepMillis: 1 ].
				self assert: (ready at: 1) == listener.
				self assert: (ready at: 2) == server.
				self assert: (ready at: 3) == plainServer ] ensure: [ late close ] ] ] ] ensure: [ listener close ]
]

{ #category : #tests }
NetSecureTest >> testPendingPlacesAndTheirDeadline [
	"Two places and a deadline of a second. The third connection waits until one of the first two has opened; the other never does, and is closed though nobody closed it, while the opened one goes on."
	| listener clients servers |
	listener := NetListener on: 0.
	clients := OrderedCollection new.
	servers := OrderedCollection new.
	[ self should: [ listener pendingPlaces: 0 deadlineMillis: 1000 ] raise: NetError.
	  listener pendingPlaces: 2 deadlineMillis: 1000.
	  listener pendingPlaces: 2 deadlineMillis: 1000.
	  self should: [ listener pendingPlaces: 3 deadlineMillis: 1000 ] raise: NetError.
	  3 timesRepeat: [ clients add: (NetSocket connectToPort: listener port timeoutMillis: self patience) ].
	  2 timesRepeat: [ servers add: (listener acceptTimeout: self patience) ].
	  self assert: (listener acceptTimeout: 20) isNil.
	  self assert: (NetSocket readyAmong: { listener } timeoutMillis: 0) isEmpty.
	  servers first opened.
	  self assert: (NetSocket readyAmong: { listener } timeoutMillis: self patience) size equals: 1.
	  servers add: (listener acceptTimeout: self patience).
	  servers last close.
	  self assert: (NetSocket readyAmong: { servers at: 2 } timeoutMillis: self patience) size equals: 1.
	  self should: [ (servers at: 2) opened ] raise: NetError.
	  self should: [ (servers at: 2) write: #[1] ] raise: NetError.
	  self assert: ((clients at: 2) hasClosedWithin: self patience).
	  servers first write: #[7].
	  self assert: ((clients at: 1) next: 1 timeout: self patience) equals: #[7] ] ensure: [
		clients do: [ :each | each isNil ifFalse: [ each close ] ].
		servers do: [ :each | each isNil ifFalse: [ each close ] ].
		listener close ]
]
