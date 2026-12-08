"I am the stand-ins' protocol (ADR-T01 D.2-D.3, the decision T10): abstract and never
instantiated, my own method dictionary is what a stand-in answers itself. A stand-in is the form a
remote object has outside its home: an object of the remote object's own class (a subclass of
RemoteObject) whose header carries the bit H0.6, REMOTE, and whose body is its OID (16 bytes) and
its timeline (8 bytes), immutable (tag 1), so that every process may read it, none write it, and
it crosses actors, futures and shared cells as an ActorReference does. for:oid:timeline: on my
class side is the one maker; basicNew never makes one.

A send to a stand-in is looked up here only, with no walk to a superclass, so a stand-in inherits
nothing: what Object or RemoteObject define or come to define does not change what it answers. My
methods run with the stand-in as their receiver: == and ~~ (two stand-ins of one OID and timeline
are identical, compared by their bodies), hash and identityHash (the OID's last four bytes as a
big-endian unsigned Integer, modulo 2^30, the resident's too), class (the real class, from the
header, so that isKindOf:, isMemberOf: and respondsTo: answer truthfully), isNil, notNil, ifNil:,
ifNotNil:, ifNil:ifNotNil:, isValue (false), isRemote (true), yourself, printOn:, printString,
displayString and displayOn: (local: the class name and 'remote' with the OID in hex, so that the
tools and the Transcript need no round trip), oid and timeline, and deepCopy and deepCopyIn:
(myself: a deep copy answers a stand-in as itself, as it answers the other protocol objects, D174
(3)). Every other message — perform:,
instVarAt:, = and copy among them — goes to the stand-in's class as remoteForward: aSelector
arguments: anArray to: aStandIn (RemoteObject class), with no Message and no doesNotUnderstand:.
Inlined control (ifTrue: and its kin with literal blocks) never sends, so a remote Boolean is
resolved first."
Class {
	#name : #RemoteStandIn,
	#superclass : #RemoteObject,
	#category : 'Kernel-Objects'
}

{ #category : #'instance creation' }
RemoteStandIn class >> for: aClass oid: aByteArray timeline: anInteger [
	"A fresh stand-in of the remote object aByteArray names (its 16-byte OID, TESSERA §1.1.1) on
	timeline anInteger (0 <= t < 2^64), of class aClass, a subclass of RemoteObject other than me
	(ADR-T01 D.1). Anyone may make one: an OID is not a capability (TESSERA §6.3), authority is
	decided at the home. Its identity hash is the OID's (TESSERA edition 16 R5.4)."
	<primitive: #standInNew>
	^ InvalidArgument signal: 'RemoteStandIn for:oid:timeline: takes a subclass of RemoteObject other than RemoteStandIn, an OID of 16 bytes as a ByteArray and an Integer timeline 0 <= t < 2^64 (ADR-T01 D.1)'
]

{ #category : #comparing }
RemoteStandIn >> == anObject [
	"Whether anObject is a stand-in of the same remote object: its OID and its timeline equal
	mine, whatever the two objects' words (ADR-T01 D.4); a stand-in is identical to nothing
	else."
	<primitive: #identityEqual>
	self primitiveFailed
]

{ #category : #comparing }
RemoteStandIn >> ~~ anObject [
	^ (self == anObject) not
]

{ #category : #comparing }
RemoteStandIn >> hash [
	"The identity hash: two stand-ins of one remote object are identical, so they hash alike."
	<primitive: #identityHash>
	self primitiveFailed
]

{ #category : #comparing }
RemoteStandIn >> identityHash [
	"The OID's last four bytes as a big-endian unsigned Integer, modulo 2^30 (TESSERA edition 16
	R5.4), fixed when the stand-in was made; the resident of the OID's too (ADR-T01 B.4)."
	<primitive: #identityHash>
	self primitiveFailed
]

{ #category : #accessing }
RemoteStandIn >> class [
	"The remote object's own class, from the header (ADR-T01 D.3)."
	<primitive: #objectClass>
	self primitiveFailed
]

{ #category : #accessing }
RemoteStandIn >> yourself [
	^ self
]

{ #category : #copying }
RemoteStandIn >> deepCopy [
	"Myself: a stand-in is a protocol object, as an ActorReference is, and a deep copy answers it
	as itself (D174 (3)), with no round trip to the home. copy is forwarded: only the home can
	copy a remote object (ADR-T01 B.1)."
	^ self
]

{ #category : #copying }
RemoteStandIn >> deepCopyIn: copies [
	"Myself, as a referent of a deep copy (Object >> deepCopy): the copy shares the stand-in,
	which is immutable and names the same remote object (D174 (3)). Answered here, so that a deep
	copy of an object holding a stand-in sends nothing to the home."
	^ self
]

{ #category : #accessing }
RemoteStandIn >> oid [
	"A fresh ByteArray of the remote object's 16-byte OID (TESSERA §1.1.1)."
	<primitive: #standInOid>
	self primitiveFailed
]

{ #category : #accessing }
RemoteStandIn >> timeline [
	"The timeline the stand-in names, an Integer 0 <= t < 2^64."
	<primitive: #standInTimeline>
	self primitiveFailed
]

{ #category : #testing }
RemoteStandIn >> isNil [
	^ false
]

{ #category : #testing }
RemoteStandIn >> notNil [
	^ true
]

{ #category : #testing }
RemoteStandIn >> ifNil: aBlock [
	^ self
]

{ #category : #testing }
RemoteStandIn >> ifNotNil: aBlock [
	^ aBlock cull: self
]

{ #category : #testing }
RemoteStandIn >> ifNil: nilBlock ifNotNil: notNilBlock [
	^ notNilBlock cull: self
]

{ #category : #testing }
RemoteStandIn >> isValue [
	^ false
]

{ #category : #testing }
RemoteStandIn >> isRemote [
	"A stand-in is the remote object outside its home (ADR-T01 D.1)."
	^ true
]

{ #category : #testing }
RemoteStandIn >> isKindOf: aClass [
	^ self class == aClass or: [ self class inheritsFrom: aClass ]
]

{ #category : #testing }
RemoteStandIn >> isMemberOf: aClass [
	^ self class == aClass
]

{ #category : #testing }
RemoteStandIn >> respondsTo: aSymbol [
	"What the remote object's class answers, so that respondsTo: #reserve is truthful."
	^ self class canUnderstand: aSymbol
]

{ #category : #printing }
RemoteStandIn >> printOn: aStream [
	"Local (ADR-T01 D.3): the class name and 'remote' with the OID in hex, never a round trip to
	the home, which may be out of reach."
	| name digits |
	name := self class name.
	digits := '0123456789abcdef'.
	aStream
		nextPutAll: (name first isVowel ifTrue: [ 'an ' ] ifFalse: [ 'a ' ]);
		nextPutAll: name;
		nextPutAll: ' (remote '.
	self oid do: [ :byte |
		aStream
			nextPut: (digits at: (byte bitShift: -4) + 1);
			nextPut: (digits at: (byte bitAnd: 15) + 1) ].
	aStream nextPut: $)
]

{ #category : #printing }
RemoteStandIn >> printString [
	^ [ :builder | self printOn: builder. builder contents ] value: StringBuilder new
]

{ #category : #printing }
RemoteStandIn >> displayString [
	^ self printString
]

{ #category : #printing }
RemoteStandIn >> displayOn: aStream [
	aStream nextPutAll: self displayString
]
