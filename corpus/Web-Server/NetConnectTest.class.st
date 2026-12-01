"The outgoing connection of the branch TESSERA (ADR-T01 F row H4; slice tessera-hood-connect) over the loopback network: NetSocket class >> connectToPort:timeoutMillis: (netConnect) reaches a NetListener bound on port 0 at the port it answers (netLocalPort), and the socket it answers is an accepted connection's twin — bytes go both ways, a shut-down direction is read as the end of its input, a close ends it — held by the connecting process, whose holding another process cannot share (slice WS-MV3b). A port must be granted (the branch's decision T32; slice tessera-hood-grant): every open listener of the image counts, whichever of its processes bound it, and manytalk test grants no other port, so a port no listener of the image holds — one closed a moment ago — signals NetError naming the rule before any attempt, with a time limit and with the operating system's own, never nil. That a granted port nothing listens on answers nil — a peer that is down is normal — is run's (crates/manytalk/tests/run.rs, with run --connect). A port outside 1 to 65535, or a timeout that is no SmallInteger of at least 0, signals NetError before any connection is tried. Every socket and listener is closed whatever the outcome."
Class {
	#name : #NetConnectTest,
	#superclass : #TestCase,
	#category : 'Web-Server'
}

{ #category : #support }
NetConnectTest >> patience [
	"How long a step that succeeds at once on loopback may take before the test fails, in milliseconds."
	^ 5000
]

{ #category : #support }
NetConnectTest >> withListenerDo: aBlock [
	"Evaluate aBlock with a listener on a free port of 127.0.0.1, closed afterwards whatever happens."
	| listener |
	listener := NetListener on: 0.
	^ [ aBlock value: listener ] ensure: [ listener close ]
]

{ #category : #support }
NetConnectTest >> connectTo: aListener do: aBlock [
	"Connect to aListener's port, accept the connection, and evaluate aBlock with the connecting socket and the accepted one, both closed afterwards whatever happens."
	| client |
	client := NetSocket connectToPort: aListener port timeoutMillis: self patience.
	self deny: client isNil.
	^ [ | server |
		server := aListener acceptTimeout: self patience.
		self deny: server isNil.
		[ aBlock value: client value: server ] ensure: [ server close ] ] ensure: [ client close ]
]

{ #category : #support }
NetConnectTest >> closedPort [
	"A port of 127.0.0.1 that a listener held a moment ago and nothing holds now."
	| listener port |
	listener := NetListener on: 0.
	port := listener port.
	listener close.
	^ port
]

{ #category : #tests }
NetConnectTest >> testAConnectionReachesTheListenersPort [
	"The port a listener bound on port 0 answers is the one a connection reaches: the listener accepts it, and the connecting side is a NetSocket of a handle of its own."
	self withListenerDo: [ :listener |
		self deny: listener port = 0.
		self connectTo: listener do: [ :client :server |
			self assert: (client isKindOf: NetSocket).
			self assert: client isOpen.
			self assert: client handle isInteger.
			self deny: client handle = server handle ] ]
]

{ #category : #tests }
NetConnectTest >> testBytesGoBothWays [
	"A message from the connecting side and an answer from the accepting side, each read whole by the other; once the connecting side closes, the accepting side reads the end of its input."
	self withListenerDo: [ :listener |
		self connectTo: listener do: [ :client :server |
			client write: 'ping' utf8Encoded.
			self assert: (server next: 4 timeout: self patience) equals: 'ping' utf8Encoded.
			server write: 'pong' utf8Encoded.
			self assert: (client next: 4 timeout: self patience) equals: 'pong' utf8Encoded.
			client close.
			self deny: client isOpen.
			self assert: (server hasClosedWithin: self patience).
			self should: [ client write: #[1] ] raise: NetError ] ]
]

{ #category : #tests }
NetConnectTest >> testARequestAndItsResponseEachEndTheirDirection [
	"The connecting side sends its request whole and shuts its direction; the accepting side reads it and the end of its input, then answers and shuts its own; the connecting side reads the answer and the end — the read of a socket whose both directions are shut, which macOS made fail before the slice."
	self withListenerDo: [ :listener |
		self connectTo: listener do: [ :client :server |
			client write: 'request' utf8Encoded.
			client shutdown.
			self assert: (server next: 7 timeout: self patience) equals: 'request' utf8Encoded.
			self assert: (server hasClosedWithin: self patience).
			server write: 'response' utf8Encoded.
			server shutdown.
			self assert: (client next: 8 timeout: self patience) equals: 'response' utf8Encoded.
			self assert: (client hasClosedWithin: self patience) ] ]
]

{ #category : #tests }
NetConnectTest >> testTheConnectingProcessHoldsTheConnection [
	"The connecting process holds the connection as an accepting one holds its own (slice WS-MV3b): a read of its handle from another process is refused before effect, while the holder reads on."
	self withListenerDo: [ :listener |
		self connectTo: listener do: [ :client :server | | handle task |
			handle := client handle.
			task := Task execute: [
				[ NetSocket primRead: handle max: 1 timeout: 0.
				#read ] on: NetError do: [ :error | error return: #refused ] ].
			self assert: task value equals: #refused.
			server write: 'x' utf8Encoded.
			self assert: (client next: 1 timeout: self patience) equals: 'x' utf8Encoded ] ]
]

{ #category : #support }
NetConnectTest >> refusalOf: aPort timeoutMillis: millisecondsOrNil [
	"The messageText of the NetError a connection to aPort signals, or 'connected' or 'nil' when it signals none."
	^ [ | socket |
		socket := NetSocket connectToPort: aPort timeoutMillis: millisecondsOrNil.
		socket isNil
			ifTrue: [ 'nil' ]
			ifFalse: [ socket close. 'connected' ] ] on: NetError do: [ :error | error return: error messageText ]
]

{ #category : #tests }
NetConnectTest >> testAPortNoListenerOfTheImageHoldsIsRefused [
	"A port none of the image's open listeners is bound to — a listener's, closed since — is not granted under manytalk test (T32): NetError names the rule before any attempt, under a time limit and under the operating system's own, never nil, which says try again."
	| port limited unlimited |
	port := self closedPort.
	limited := self refusalOf: port timeoutMillis: self patience.
	unlimited := self refusalOf: port timeoutMillis: nil.
	self assert: (limited includesSubstring: 'not granted').
	self assert: (limited includesSubstring: 'manytalk run --connect').
	self assert: unlimited equals: limited
]

{ #category : #tests }
NetConnectTest >> testAListenerAnotherProcessOfTheImageHoldsIsReached [
	"Every open listener of the image counts for the grant, whichever of its processes holds it (T32): a task binds one on port 0, tells its port and accepts on it; this process, which holds no listener, connects to that port without a grant."
	| ports portsRef served client |
	ports := SharedQueue new: 1.
	portsRef := ports reference.
	served := Task execute: [ | listener |
		listener := NetListener on: 0.
		(SharedQueue on: portsRef) nextPut: listener port.
		[ | accepted |
			accepted := listener acceptTimeout: 5000.
			accepted isNil ifFalse: [ accepted close ].
			accepted notNil ] ensure: [ listener close ] ].
	client := NetSocket connectToPort: ports next timeoutMillis: self patience.
	[ self deny: client isNil.
	  self assert: served value ] ensure: [ client isNil ifFalse: [ client close ] ]
]

{ #category : #tests }
NetConnectTest >> testAPortOrATimeoutOutOfRangeSignalsNetError [
	"The port is the only address the image names, 1 to 65535; the timeout is milliseconds, at least 0, or nil. Anything else fails the primitive before a connection is tried."
	#(0 -1 65536) do: [ :port |
		self should: [ NetSocket connectToPort: port timeoutMillis: 100 ] raise: NetError ].
	self should: [ NetSocket connectToPort: '80' timeoutMillis: 100 ] raise: NetError.
	self should: [ NetSocket connectToPort: self closedPort timeoutMillis: -1 ] raise: NetError.
	self should: [ NetSocket connectToPort: self closedPort timeoutMillis: 'soon' ] raise: NetError.
	"The error names the argument it finds wrong, not the grant (T32)."
	self assert: ((self refusalOf: 65536 timeoutMillis: 100) includesSubstring: '1 to 65535').
	self assert: ((self refusalOf: self closedPort timeoutMillis: -1) includesSubstring: 'timeout')
]
