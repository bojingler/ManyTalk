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
alone and define the defaults of = and hash, as IdentityObject does (§1.7.4: Object has neither),
isValue, isRemote (false: a resident is the object itself; a stand-in answers
true from RemoteStandIn's protocol), copy and deepCopy myself — a resident is copied and
deep-copied as an identity object is (D174 (3) as D180 amends it), so deepCopyIn:, deepCopyInto:
and deepCopySlotsIn: repeat IdentityObject's —, none of the rest of what IdentityObject adds
(objectId: a remote object's identity is its OID, not the image's ID). basicNew refuses me, as it
refuses the other
roots; a subclass's basicNew makes an ordinary resident, never a stand-in, which only
RemoteStandIn class >> for:oid:timeline: makes.

My class side's remoteForward:arguments:to: is where a stand-in's forwarded messages arrive, and
remoteCopyOf:mode:in: where its copies do (deepCopy, level1Copy, and a local deep copy meeting
it; ADR-T01 D.11, the decisions T53 to T57). By default no route serves the class and both
signal RemoteRouteMissing; a subclass, TESSERA's or a test fixture's, overrides them on its class
side to route the message or the copy to the remote object's home. A deep copy defers the stand-ins
it meets and asks their routes once its walk is complete, outside the walk's transaction
(RemoteDeepCopies; my class side's describesRemoteObjects tells it which objects to ask isRemote). A
resident's level1Copy copies it as deepCopy does but keeps the stand-ins it meets
(RemoteLevel1Copies), so that code means the same whether it holds a resident or a stand-in."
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

{ #category : #forwarding }
RemoteObject class >> objectOfStandIn: aStandIn [
	"What RemoteStandIn class >> for:oid:timeline: answers for aStandIn, the stand-in it has just
	made for a class of mine: aStandIn. A subclass whose homes run in this image answers the object
	itself, where the sender is the code of a turn at the object's home (ADR-T01 D.4): there a
	reference to the object is the object, so that the two are ==."
	^ aStandIn
]

{ #category : #testing }
RemoteObject class >> describesRemoteObjects [
	"My instances, and my subclasses', are remote objects: residents, or stand-ins (ADR-T01 B.1,
	D.1). A deep copy asks it of a referent's class (RemoteDeepCopies >> defersCopyOf:)."
	^ true
]

{ #category : #'class definition' }
RemoteObject class >> layoutAdvice [
	"Why the objects of my subclasses keep the variables they have, and what to do instead: the end of
	a sentence that begins with 'the objects of Crate'. PackageManager reads it from the pragma when a
	change of a subclass's header asks for other variables or for a new version, and never runs it, as
	it runs no method of a program's class side. An extension that keeps such objects says its own by
	defining this message on the class side of its class, with a pragma of its own; the nearest class
	up the line counts, and a pragma without a String counts as none."
	<layoutAdvice: 'may be known to other nodes, or kept by a home, with the variables they have now: define a class of another name with the variables you want and move the contents over with a message'>
	^ self
]

{ #category : #copying }
RemoteObject class >> remoteCopyOf: aStandIn mode: aSymbol in: copies [
	"A copy of the remote object aStandIn names, a stand-in of an instance of the receiver (ADR-T01
	D.11): mode #deep for its deepCopy (the decision T53: a local copy with nothing remote left in
	it, from one snapshot at the home), #level1 for its level1Copy (T54: the home's objects copied,
	every other kept as a stand-in), #inGraph when a local deep copy meets it (T57: a deeply
	immutable remote object copied in, a mutable one refused with DeepCopyRefused). copies is the
	deep copy's dictionary, in which the route records the stand-in's copy; the entry under copies
	itself is the copy's own, #level1 marking a level1 copy (which never asks a route), else what a
	route keeps for the rest of the copy. A subclass routes it to the home; here no route serves
	the class: RemoteRouteMissing."
	^ RemoteRouteMissing signalFor: self selector: (aSymbol == #level1
			ifTrue: [ #level1Copy ]
			ifFalse: [ #deepCopy ])
]

{ #category : #'instance creation' }
RemoteObject class >> privateNewWithOid: aByteArray [
	"A fresh instance of the receiver, as basicNew's, whose identity hash is that of the OID
	aByteArray, 16 bytes, from the start (ADR-T01 B.4; TESSERA edition 18 R5.4), as its stand-ins'
	is. For the code of a home, which gives the object that OID in its table: the object does not
	hold it."
	<primitive: #residentNew>
	^ InvalidArgument signal: 'RemoteObject class privateNewWithOid: takes an OID of 16 bytes as a ByteArray, and a class of remote objects that has instances'
]

{ #category : #comparing }
RemoteObject >> = anObject [
	"The default equality of two residents: identity, as IdentityObject's (§1.7.4; ADR-T01 B.4). A
	subclass that overrides me overrides hash too. Sent only with an identity object: = with a value
	is false, and ~= is the negation of my answer, both the runtime's. I decide within the home alone:
	= with a stand-in on either side is ==, the runtime's too, and asks no class (§1.12)."
	<primitive: #semanticEqual>
	self primitiveFailed
]

{ #category : #comparing }
RemoteObject >> hash [
	"The default hash: the definitive identity hash (§2.2), which a resident's OID gives (ADR-T01
	B.4). Equal objects answer equal hashes, so a subclass that overrides = overrides me."
	<primitive: #semanticHash>
	self primitiveFailed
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
	"Inside its home a resident is copied as an identity object is (IdentityObject >> copy): in one
	transaction when another execution may write it (basicIsShared, D178), so that the copy is one
	view of it. A stand-in forwards copy to the home, which alone can make a copy of a remote object
	(ADR-T01 B.1)."
	^ self basicIsShared ifTrue: [ self atomicCopy ] ifFalse: [ self shallowCopy postCopy ]
]

{ #category : #copying }
RemoteObject >> atomicCopy [
	"As IdentityObject >> atomicCopy (D178), whose comment states what a copy in a transaction means."
	^ Transaction atomic: [ self shallowCopy postCopy ]
]

{ #category : #copying }
RemoteObject >> deepCopy [
	"Inside its home a resident is deep-copied as an identity object is (IdentityObject >>
	deepCopy, Object >> deepCopy; D174 (3), D180): the walk begins at me (deepCopyIn:), and the
	copy, a new resident, holds the deep copies of the objects of a region it reaches, each once; a
	read-only resident, a deeply immutable one, is its own copy. A stand-in it meets goes to its
	class's route once the walk is complete (RemoteDeepCopies, RemoteStandIn >> deepCopyIn:,
	ADR-T01 D.11); a stand-in's own deepCopy is its protocol's."
	^ LocalDeepCopies deepCopyOf: self
]

{ #category : #copying }
RemoteObject >> level1Copy [
	"Inside its home a resident's level1Copy (ADR-T01 D.11, the decision T54) is its deepCopy
	with every stand-in it meets kept as itself, as a stand-in's level1Copy keeps every object out
	of the home: the walk's map holds itself as its own key, the mark RemoteStandIn >> deepCopyIn:
	reads (RemoteLevel1Copies). A read-only resident is its own copy."
	^ RemoteLevel1Copies deepCopyOf: self
]

{ #category : #copying }
RemoteObject >> deepCopyIn: copies [
	"As IdentityObject >> deepCopyIn: (D180): my copy in copies; else myself, recorded as my own
	copy, when I am no object of a region (basicIsInRegion: a read-only resident); else a new copy
	(deepCopyInto:), after copies has made sure, when another execution may write me
	(basicIsShared), that the walk runs inside one transaction (DeepCopies >> ensureTransaction)."
	^ copies at: self ifAbsent: [
		self basicIsInRegion
			ifTrue: [
				self basicIsShared ifTrue: [ copies ensureTransaction ].
				self deepCopyInto: copies ]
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
	objects, replaced by what copies answers for the object it holds (DeepCopies >>
	copyOf:inSlot:of:, copyOf:inElement:of:): its deep copy, or a stand-in as itself until the walk is
	complete."
	1 to: self class instSize do: [ :index |
		self instVarAt: index put: (copies copyOf: (self instVarAt: index) inSlot: index of: self) ].
	(self class instanceShape == #pointers) ifTrue: [
		1 to: self basicSize do: [ :index |
			self
				basicAt: index
				put: (copies copyOf: (self basicAt: index) inElement: index of: self) ] ]
]
