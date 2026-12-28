"I am what the clients of TESSERA's processes have in common (TM7's slice 7d; §6.5.4): one open channel (TesseraChannelLink), on which one request goes out and its answer comes back before the next, for a process or a test with nothing else to do. to:port:role:peerRole:over: opens it in one role of this machine to one machine in one role, over the machine's connections (TesseraConnections); my subclasses name the peer's role and speak its wire.

nil answers for a client where no channel opens: nobody listens, the port is not granted (decision T32), or the peer ended the connection, which says no more. TesseraTrustRefused says that this machine refused the peer, or itself. isBehind says that the channel's credentials are no longer the newest of the two machines (TesseraConnections isBehind:). A channel that breaks, or an answer that cannot be read, signals NetError or TesseraFrameError."
Class {
	#name : #TesseraWireClient,
	#superclass : #IdentityObject,
	#instVars : [ 'link', 'connections' ],
	#category : 'Tessera-Net'
}

{ #category : #bounds }
TesseraWireClient class >> connectMillis [
	"How long one attempt to connect may take, which the client waits for: enough between any two machines."
	^ 2000
]

{ #category : #'instance creation' }
TesseraWireClient class >> to: aMachineId port: aPort role: aRole peerRole: anotherRole over: someConnections [
	"A client of the machine aMachineId in the role anotherRole, listening at the place aPort (TesseraConnections), this machine speaking in the role aRole over a channel of someConnections; nil where no channel opens."
	| link |
	link := [ someConnections openTo: aMachineId port: aPort role: aRole peerRole: anotherRole millis: self connectMillis ]
		on: NetError
		do: [ :e | e return: nil ].
	link isNil ifTrue: [ ^ nil ].
	^ self new setLink: link over: someConnections
]

{ #category : #'instance creation' }
TesseraWireClient class >> to: aMachineId port: aPort role: aRole peerRole: anotherRole over: someConnections within: someMillis [
	"A client as to:port:role:peerRole:over: makes it, trying again 100 ms after each attempt while no channel opens, until someMillis have passed; nil when none does. An attempt that has begun by then goes to its end: connectMillis more where nobody takes the connection, the opening deadline where somebody takes it and says nothing."
	| var client deadline |
	deadline := SystemClock monotonicMillis + someMillis.
	[ client := self to: aMachineId port: aPort role: aRole peerRole: anotherRole over: someConnections.
	  client isNil and: [ SystemClock monotonicMillis < deadline ] ] whileTrue: [ SystemClock sleepMillis: 100 ].
	^ client
]

{ #category : #connections }
TesseraWireClient >> close [
	link close
]

{ #category : #connections }
TesseraWireClient >> isClosed [
	"Whether my channel is known to have ended: by me, or found at a use of it."
	^ link isClosed
]

{ #category : #initialization }
TesseraWireClient >> setLink: aLink over: someConnections [
	link := aLink.
	connections := someConnections
]

{ #category : #connections }
TesseraWireClient >> isBehind [
	"Whether my channel is open and another in its place would be bound to a later credential (TesseraConnections isBehind:)."
	^ link isOpen and: [ connections isBehind: link ]
]
