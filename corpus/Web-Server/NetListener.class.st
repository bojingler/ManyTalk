"A listening TCP socket on 127.0.0.1, identified by the small integer handle mt-net hands out: on: binds loopback alone (ADR-008). accept answers a NetSocket per connection. Every primitive is described in PRIMITIVES.md; a failed primitive falls through to the method body, which signals NetError.

For TESSERA (ADR-T01 F row H7; slice tessera-carrier; TESSERA §6.5.4) pendingPlaces:deadlineMillis: bounds the connections that have not opened yet: each one I accept holds one of so many places until NetSocket >> opened or close gives it back, none is accepted while no place is free, and the pool closes one that has not opened at its deadline by itself. One rule holds for all listeners of the process that take one.

For TESSERA too (its decision T70; slice tessera-network) onAddress:port: listens on another address of the machine, where manytalk run --listen granted it. What such a listener accepts carries no byte before it is secured (NetSocket secureAs:): a read or a write before that fails and closes the connection."
Class {
	#name : #NetListener,
	#superclass : #IdentityObject,
	#instVars : [ 'handle', 'port' ],
	#category : 'Web-Server'
}

{ #category : #'instance creation' }
NetListener class >> on: aPort [
	"Listen on 127.0.0.1 at aPort; 0 asks the operating system for a free port, which port then answers."
	| handle |
	handle := self primListen: aPort.
	^ self basicNew setHandle: handle port: (self primLocalPort: handle)
]

{ #category : #'instance creation' }
NetListener class >> onAddress: aString port: aPort [
	"Listen on the address aString of this machine at aPort: a literal IPv4 or IPv6 address, '192.0.2.7' or '2001:db8::7'. One of loopback needs no grant, and there aPort may be 0; any other must be named, with the port, by manytalk run --listen (TESSERA's decision T70)."
	| handle |
	handle := self primListen: aString port: aPort.
	^ self basicNew setHandle: handle port: (self primLocalPort: handle)
]

{ #category : #'instance creation' }
NetListener class >> onHandle: aHandle port: aPort [
	"The listener whose SmallInteger handle another process bound and handed over (the listener actor of HttpServer is built this way, ADR-017 J); nothing is bound here."
	^ self basicNew setHandle: aHandle port: aPort
]

{ #category : #querying }
NetListener class >> openPorts [
	"{ port. when it was bound, in milliseconds of the wall clock } of each listener that is open in this image, whoever holds it, the oldest first."
	| bytes number |
	bytes := self primLocalPort: nil.
	number := [ :from :to | (from to: to) inject: 0 into: [ :all :each | all * 256 + (bytes at: each) ] ].
	^ ((1 to: bytes size by: 10) collect: [ :each | { number value: each value: each + 1. number value: each + 2 value: each + 9 } ]) asArray
]

{ #category : #primitives }
NetListener class >> primListen: aPort [
	<primitive: #netListen>
	^ NetError signal: 'cannot listen on 127.0.0.1 port ', aPort printString
]

{ #category : #primitives }
NetListener class >> primListen: aString port: aPort [
	"As primListen: on the address aString (netListen with two arguments). The host's reason does not reach the image, so the body names the rule."
	<primitive: #netListen>
	^ NetError signal: 'cannot listen on ', aString printString, ' port ', aPort printString, ': not a literal address of this machine, not granted (manytalk run --listen <address>:<port> grants one beyond loopback), or in use'
]

{ #category : #primitives }
NetListener class >> primLocalPort: aHandleOrNil [
	"The port of a listener; for nil ten bytes for each open one (openPorts)."
	<primitive: #netLocalPort>
	^ NetError signal: 'not an open listener: ', aHandleOrNil printString
]

{ #category : #primitives }
NetListener class >> primAccept: aHandle timeout: milliseconds [
	<primitive: #netAccept>
	^ NetError signal: 'accept failed on listener ', aHandle printString
]

{ #category : #primitives }
NetListener class >> primClose: aHandle [
	<primitive: #netClose>
	^ NetError signal: 'cannot close handle ', aHandle printString
]

{ #category : #primitives }
NetListener class >> primPending: aHandle places: aCount deadline: milliseconds [
	"Hold the connections the listener accepts from now on to a number of pending places and a deadline (netPending; ADR-T01 F row H7)."
	<primitive: #netPending>
	^ NetError signal: 'cannot hold listener ', aHandle printString, ' to ', aCount printString, ' pending places for ', milliseconds printString, ' ms: a number is out of range (1 to 1024 places, 1 to 600000 ms), another rule stands in this process, or the listener is closed or under a server''s admission'
]

{ #category : #initialization }
NetListener >> setHandle: aHandle port: aPort [
	handle := aHandle.
	port := aPort
]

{ #category : #accessing }
NetListener >> handle [
	^ handle
]

{ #category : #accessing }
NetListener >> port [
	^ port
]

{ #category : #testing }
NetListener >> isOpen [
	^ handle notNil
]

{ #category : #accepting }
NetListener >> accept [
	"The next connection, waiting as long as it takes."
	^ self acceptTimeout: nil
]

{ #category : #accepting }
NetListener >> acceptTimeout: milliseconds [
	"A NetSocket for the next connection, or nil when none arrives within milliseconds (nil waits indefinitely)."
	| connection |
	handle isNil ifTrue: [ ^ NetError signal: 'the listener is closed' ].
	connection := self class primAccept: handle timeout: milliseconds.
	connection isNil ifTrue: [ ^ nil ].
	^ NetSocket onHandle: connection
]

{ #category : #accepting }
NetListener >> pendingPlaces: aCount deadlineMillis: milliseconds [
	"Before my first accept: at most aCount connections accepted by me, and by every listener of the process that takes this rule, are pending at a time, each until it is told that it has opened (NetSocket >> opened) or is closed, and for milliseconds at most; then the pool closes it, whatever the image does. While no place is free I accept none: the next connections wait in the backlog. The rule is one for the process: another one signals NetError while a listener holds to the first or a connection is pending (ADR-T01 F row H7; TESSERA §6.5.4)."
	handle isNil ifTrue: [ ^ NetError signal: 'the listener is closed' ].
	self class primPending: handle places: aCount deadline: milliseconds
]

{ #category : #lifecycle }
NetListener >> close [
	handle isNil ifTrue: [ ^ self ].
	[ self class primClose: handle ] ensure: [ handle := nil ]
]
