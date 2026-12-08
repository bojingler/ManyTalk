"I am the third root under Object (ADR-T01 B.1, the decision T10; spec §1, whose wording for
the third root is the administrator's), the abstract root of the remote objects of TESSERA
(spec/TESSERA_foundation_specification.md). An instance of a subclass of mine is resident in
exactly one home (TESSERA §1.1.2): an ordinary identity object there, whose fields may hold any
object of the corpus. Outside its home a remote object is represented by a stand-in: an object of
its own class marked by the header bit H0.6, REMOTE, whose sends the virtual machine looks up in
the stand-ins' protocol, RemoteStandIn, and whose other messages it forwards to the class side's
remoteForward:arguments:to: (ADR-T01 D.1-D.3).

I declare no #kind: my subclasses are identity objects, physically, while the hierarchy says that
a remote object is neither a value nor an ordinary identity object. So I inherit Object's protocol
alone and define isValue, isRemote (false: a resident is the object itself; a stand-in answers
true from RemoteStandIn's protocol), copy and deepCopy myself — a resident is copied and
deep-copied as an identity object is (D174 (3)), so deepCopyIn:, deepCopyInto: and
deepCopySlotsIn: repeat IdentityObject's —, none of the rest of what IdentityObject adds
(objectId: a remote object's identity is its OID, not the image's ID). basicNew refuses me, as it
refuses the other
roots; a subclass's basicNew makes an ordinary resident, never a stand-in, which only
RemoteStandIn class >> for:oid:timeline: makes.

My class side's remoteForward:arguments:to: is where a stand-in's forwarded messages arrive. By
default no route serves the class and it signals RemoteRouteMissing; a subclass, TESSERA's or a
test fixture's, overrides it on its class side to route the message to the remote object's
home."
Class {
	#name : #RemoteObject,
	#superclass : #Object,
	#category : 'Kernel-Objects'
}

{ #category : #forwarding }
RemoteObject class >> remoteForward: aSelector arguments: anArray to: aStandIn [
	"A message the stand-ins' protocol does not answer, sent to aStandIn, a stand-in of an
	instance of the receiver (ADR-T01 D.2, D.5): the virtual machine sends this to the stand-in's
	own class with the selector, a fresh Array of the arguments and the stand-in, an ordinary send
	of the class object — no Message is built and no doesNotUnderstand: sent. A subclass routes it
	to the home (TESSERA's router, or a test fixture's answer) and answers what the home answered.
	Here no route serves the class: RemoteRouteMissing."
	^ RemoteRouteMissing signalFor: self selector: aSelector
]

{ #category : #testing }
RemoteObject >> isValue [
	"A remote object is not a value (§1.1): it has identity, its OID (ADR-T01 B.4)."
	^ false
]

{ #category : #testing }
RemoteObject >> isRemote [
	"A resident, in its home, is the remote object itself, not its stand-in (ADR-T01 B.2); a
	stand-in answers true from the stand-ins' protocol, which it looks isRemote up in first. Object
	defines no isRemote (the small hood): only a remote object's class answers it."
	^ false
]

{ #category : #copying }
RemoteObject >> copy [
	"Inside its home a resident is copied as an identity object is; a stand-in forwards copy to
	the home, which alone can make a copy of a remote object (ADR-T01 B.1)."
	^ self shallowCopy postCopy
]

{ #category : #copying }
RemoteObject >> deepCopy [
	"Inside its home a resident is deep-copied as an identity object is (IdentityObject >>
	deepCopy, D174 (3)): the copy, a new resident, holds the deep copies of the objects the caller
	owns that it reaches, each once; a read-only resident, a deeply immutable one, is its own copy.
	A stand-in answers itself from the stand-ins' protocol."
	self isReadOnly ifTrue: [ ^ self ].
	^ self deepCopyInto: IdentityDictionary new
]

{ #category : #copying }
RemoteObject >> deepCopyIn: copies [
	"As IdentityObject >> deepCopyIn:: my copy in copies; else, when the caller owns me, a new
	one; else myself, recorded as my own copy (D174 (3))."
	^ copies at: self ifAbsent: [
		self isOwnedByCaller
			ifTrue: [ self deepCopyInto: copies ]
			ifFalse: [ copies at: self put: self ] ]
]

{ #category : #copying }
RemoteObject >> deepCopyInto: copies [
	"As IdentityObject >> deepCopyInto:: a new shallow copy of me, recorded in copies before my
	fields are visited, whose slots then hold the deep copies of what mine hold."
	| copy |
	copy := self shallowCopy.
	copies at: self put: copy.
	copy deepCopySlotsIn: copies.
	^ copy
]

{ #category : #copying }
RemoteObject >> deepCopySlotsIn: copies [
	"As IdentityObject >> deepCopySlotsIn:: each named slot, and each indexed one when it holds
	objects, replaced by its deep copy."
	1 to: self class instSize do: [ :index |
		self instVarAt: index put: ((self instVarAt: index) deepCopyIn: copies) ].
	(self class instanceShape == #pointers) ifTrue: [
		1 to: self basicSize do: [ :index |
			self basicAt: index put: ((self basicAt: index) deepCopyIn: copies) ] ]
]
