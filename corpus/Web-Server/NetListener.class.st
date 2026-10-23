"A listening TCP socket on 127.0.0.1, identified by the small integer handle mt-net hands out. The address is fixed by ADR-008: the primitive binds loopback only, and no primitive exists in the image for binding anything else. accept answers a NetSocket per connection. Every primitive is described in PRIMITIVES.md; a failed primitive falls through to the method body, which signals NetError."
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
NetListener class >> onHandle: aHandle port: aPort [
	"The listener whose SmallInteger handle another process bound and handed over (the listener actor of HttpServer is built this way, ADR-017 J); nothing is bound here."
	^ self basicNew setHandle: aHandle port: aPort
]

{ #category : #primitives }
NetListener class >> primListen: aPort [
	<primitive: #netListen>
	^ NetError signal: 'cannot listen on 127.0.0.1 port ', aPort printString
]

{ #category : #primitives }
NetListener class >> primLocalPort: aHandle [
	<primitive: #netLocalPort>
	^ NetError signal: 'not an open listener: ', aHandle printString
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

{ #category : #lifecycle }
NetListener >> close [
	handle isNil ifTrue: [ ^ self ].
	[ self class primClose: handle ] ensure: [ handle := nil ]
]
