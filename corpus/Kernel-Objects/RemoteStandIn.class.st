"I am the stand-ins' protocol (ADR-T01 D.2-D.3, the decision T10): abstract and never
instantiated, my own method dictionary is what a stand-in answers itself. A stand-in is the form a
remote object has outside its home: an object of the remote object's own class (a subclass of
RemoteObject) whose header carries the bit H0.6, REMOTE, and whose body is its OID (16 bytes) and
its timeline (8 bytes), immutable (tag 1), so that every process may read it, none write it, and
it crosses actors, futures and shared cells as an ActorReference does. for:oid:timeline: on my
class side is the one maker; basicNew never makes one.

A send to a stand-in is looked up here only, with no walk to a superclass, so a stand-in inherits
nothing: what Object or RemoteObject define or come to define does not change what it answers. My
methods run with the stand-in as their receiver: hash (the OID's last four bytes
as a big-endian unsigned Integer, modulo 2^30, the resident's too), class (the real class, from the
header, so that isKindOf:, isMemberOf: and respondsTo: answer truthfully), isNil, notNil, ifNil:,
ifNotNil:, ifNil:ifNotNil:, isValue (false), isRemote (true), yourself, printOn:, printString,
displayString and displayOn: (local: the class name and 'remote' with the OID in hex, so that the
tools and the Transcript need no round trip), oid and timeline, Object's five perform: forms
(perform:withArguments: by the primitive performWithArguments, the other four delegating to it, as
Object's do), which send the selector they are given to the stand-in again, Object's header queries
basicIsInRegion and basicIsShared (from the stand-in's own header: false, a stand-in being
immutable; ADR-T01 D.3 as amended 2026-12-15), and the copies of ADR-T01 D.11
(the decisions T53 to T57): deepCopy, level1Copy, deepCopyIn: and deepCopyIfRefused:, which go to
the stand-in's class as remoteCopyOf: aStandIn mode: aSymbol in: copies (RemoteObject class).
deepCopy is a local copy with nothing remote left in it, made from one snapshot at the home;
level1Copy copies the objects of the home and keeps every object outside it as a stand-in; a local
deep copy that meets a stand-in (deepCopyIn:, once its walk is complete: RemoteDeepCopies) copies a
deeply immutable remote object in and is refused for a mutable one (DeepCopyRefused), since its one
pass would read each stand-in at its own revision. Before a turn of an actor that has me for its receiver
the runtime asks me acceptsActorMessage:, which I answer where the remote object's class says nothing of its
own. Every other message — instVarAt:, the slot
accessors basicAt:, basicAt:put:, basicSize and basicResize: (the remote object's fields, as
instVarAt:'s) and copy among them — goes to the stand-in's class as remoteForward: aSelector
arguments: anArray to: aStandIn (RemoteObject class), with no Message and no doesNotUnderstand:; a
selector a perform: form sends is forwarded so, as itself.
Inlined control (ifTrue: and its kin with literal blocks) never sends to a home: where it meets a
stand-in it is refused as for any object that is no Boolean (mustBeBoolean, which the virtual machine
sends and I answer), so a remote Boolean is resolved first. Since main's slice WS-K90 ifNil:, ifNotNil: and their two-argument forms with
literal blocks are inlined too, an identity test with nil, which a stand-in never is: my three
answer as that test does and run for a block held in a variable and for perform:.

Identity is the virtual machine's (the administrator's decision D190): the runtime answers == and
~~ before any lookup, for a stand-in as for every receiver, so I define neither. Two stand-ins of
one OID and timeline are identical, compared by their bodies (ADR-T01 D.4), and a stand-in is
identical to nothing else. So a weak structure refuses a stand-in as it refuses a value (ADR-023 A.3):
the end of one says nothing of the others. A perform: of #== or #~~ reaches the same answer, since my perform:
forms send the selector again. So it is with identityHash, and with = and ~=, which I do not define
either (§1.12, the administrator's decision of 2026-12-28): where either side is a stand-in, = answers what
== answers. No = method of a class is activated, the other object's neither, and nothing is sent. The = and
hash of a remote object's class decide within its home alone, so two objects can be = there while their
stand-ins are not. A class whose objects are to be compared by content from outside offers a selector of
its own."
Class {
	#name : #RemoteStandIn,
	#superclass : #RemoteObject,
	#category : 'Kernel-Objects'
}

{ #category : #'instance creation' }
RemoteStandIn class >> for: aClass oid: aByteArray timeline: anInteger [
	"A reference to the remote object aByteArray names (its 16-byte OID, TESSERA §1.1.1) on
	timeline anInteger (0 <= t < 2^64), of class aClass, a subclass of RemoteObject other than me
	(ADR-T01 D.1): a fresh stand-in, or the object itself where aClass says that the sender runs at
	the object's home, in whose turn the object is no stand-in (RemoteObject class >>
	objectOfStandIn:; D.4). Anyone may make one: an OID is not a capability (TESSERA §6.3), authority
	is decided at the home. A stand-in's identity hash is the OID's (TESSERA edition 18 R5.4)."
	^ aClass objectOfStandIn: (self privateFor: aClass oid: aByteArray timeline: anInteger)
]

{ #category : #private }
RemoteStandIn class >> privateFor: aClass oid: aByteArray timeline: anInteger [
	"The fresh stand-in of for:oid:timeline:, the one place where one is made. ADR-T01 D.1."
	<primitive: #standInNew>
	^ InvalidArgument signal: 'RemoteStandIn for:oid:timeline: takes a subclass of RemoteObject other than RemoteStandIn, an OID of 16 bytes as a ByteArray and an Integer timeline 0 <= t < 2^64'
]

{ #category : #comparing }
RemoteStandIn >> hash [
	"The identity hash, the OID's last four bytes as a big-endian unsigned Integer, modulo 2^30
	(TESSERA edition 18 R5.4), fixed when the stand-in was made; the resident of the OID's too
	(ADR-T01 B.4). So two stand-ins of one remote object, which are == and so =, hash alike, whatever
	hash its class defines (§1.12). identityHash answers the same: it is the runtime's, for every
	receiver (§1.7.4)."
	<primitive: #semanticHash>
	self primitiveFailed
]

{ #category : #'message handling' }
RemoteStandIn >> perform: aSymbol [
	"As Object's: a send of aSymbol to the stand-in, through its own protocol or forwarded."
	^ self perform: aSymbol withArguments: #()
]

{ #category : #'message handling' }
RemoteStandIn >> perform: aSymbol with: anObject [
	^ self perform: aSymbol withArguments: (Array with: anObject)
]

{ #category : #'message handling' }
RemoteStandIn >> perform: aSymbol with: firstObject with: secondObject [
	^ self perform: aSymbol withArguments: (Array with: firstObject with: secondObject)
]

{ #category : #'message handling' }
RemoteStandIn >> perform: aSymbol with: firstObject with: secondObject with: thirdObject [
	^ self perform: aSymbol withArguments: (Array with: firstObject with: secondObject with: thirdObject)
]

{ #category : #'message handling' }
RemoteStandIn >> perform: aSymbol withArguments: anArray [
	"Send aSymbol to the stand-in with the elements of anArray as arguments, as Object's
	perform:withArguments: does (ADR-T01 D.3; ADR-004's note for TESSERA's merge): the primitive
	reads anArray through the barrier and sends again, so the runtime answers #== and #~~ (D190),
	my protocol answers what it defines and any other selector is forwarded as itself. The refusal
	is signalled here, never forwarded."
	<primitive: #performWithArguments>
	^ InvalidArgument signal: 'perform: takes a completed Symbol, and as many arguments as that has'
]

{ #category : #accessing }
RemoteStandIn >> class [
	"The remote object's own class, from the header (ADR-T01 D.3)."
	<primitive: #objectClass>
	self primitiveFailed
]

{ #category : #reflection }
RemoteStandIn >> basicIsInRegion [
	"Object's header query, answered from my own header and never asked of the home (ADR-T01
	D.3 as amended 2026-12-15): a stand-in is immutable (tag 1), no identity object of a region,
	so false wherever it was made — a deep copy that is no TESSERA copy would answer it as itself,
	as it answers a value. The resident it names lives in its home's region, which is the home's
	to know."
	<primitive: #objectIsInRegion>
	self primitiveFailed
]

{ #category : #reflection }
RemoteStandIn >> basicIsShared [
	"Object's header query, answered from my own header and never asked of the home (ADR-T01
	D.3 as amended 2026-12-15): no execution writes a stand-in, which is immutable, so false
	wherever it was made, a shared region's allocation included; copy and deepCopy never ask it
	of a stand-in, which copies itself through its class's route."
	<primitive: #objectIsShared>
	self primitiveFailed
]

{ #category : #accessing }
RemoteStandIn >> yourself [
	^ self
]

{ #category : #copying }
RemoteStandIn >> deepCopy [
	"A local copy with nothing remote left in it (ADR-T01 D.11, the decision T53; D174 (3) as
	amended): my class's route makes it, mode #deep — TESSERA's from one snapshot of the remote
	object's graph taken at its home at one revision. Unrouted, RemoteRouteMissing; where the copy
	cannot be made so, DeepCopyRefused (deepCopyIfRefused:). copy is forwarded: only the home can
	copy a remote object (ADR-T01 B.1). The route records its copies in a RemoteDeepCopies, whose
	afterWalk puts in place what a walk of a staged copy inside a TESSERA turn deferred."
	| copies copy |
	copies := RemoteDeepCopies new.
	copy := self class remoteCopyOf: self mode: #deep in: copies.
	copies afterWalk.
	^ copy
]

{ #category : #copying }
RemoteStandIn >> level1Copy [
	"A local copy of the objects of my home that the remote object reaches, every object outside
	the home, mutable or immutable, kept as a stand-in that names it at its own home (ADR-T01 D.11,
	the decision T54): my class's route, mode #level1, given a level1 copy's map
	(RemoteLevel1Copies). It is never refused for a reference out of the home."
	^ self class remoteCopyOf: self mode: #level1 in: RemoteLevel1Copies new
]

{ #category : #copying }
RemoteStandIn >> deepCopyIn: copies [
	"Myself as a referent of a local deep copy (Object >> deepCopy): my copy in copies if I have
	one; inside a level1 copy (RemoteLevel1Copies, which marks copies by holding it as its own key)
	myself, kept as a stand-in; else what my class's route makes of me, mode #inGraph (ADR-T01
	D.11, the decision T57): TESSERA's copies a deeply immutable remote object in and refuses a
	mutable one with DeepCopyRefused, since the one pass would read each stand-in at its own
	revision. The route records my copy in copies before filling it, so that sharing and cycles
	are kept. A deep copy's walk sends me this once it is complete (RemoteDeepCopies >> afterWalk),
	outside the walk's transaction when it needed one; the walk a deep copy begins with, which knows
	nothing of me, is abandoned here for one that does (LocalDeepCopies)."
	((Behavior classOf: copies) == LocalDeepCopies and: [ copies isWalking ]) ifTrue: [ ^ copies meetStandIn ].
	^ copies at: self ifAbsent: [
		(copies at: copies ifAbsent: [ nil ]) == #level1
			ifTrue: [ copies at: self put: self ]
			ifFalse: [ self class remoteCopyOf: self mode: #inGraph in: copies ] ]
]

{ #category : #copying }
RemoteStandIn >> deepCopyIfRefused: aBlock [
	"As Object >> deepCopyIfRefused:, repeated here since a stand-in inherits nothing: my deep
	copy, or, when it is refused, the value of aBlock given the DeepCopyRefused."
	^ [ self deepCopy ] on: DeepCopyRefused do: [ :refusal | refusal return: (aBlock cull: refusal) ]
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
	"As the inlined identity test with nil answers (main's slice WS-K90): a stand-in is not nil."
	^ self
]

{ #category : #testing }
RemoteStandIn >> ifNotNil: aBlock [
	"As the inlined identity test with nil answers (main's slice WS-K90): a stand-in is not nil."
	^ aBlock cull: self
]

{ #category : #testing }
RemoteStandIn >> ifNil: nilBlock ifNotNil: notNilBlock [
	"As the inlined identity test with nil answers (main's slice WS-K90): a stand-in is not nil."
	^ notNilBlock cull: self
]

{ #category : #'error handling' }
RemoteStandIn >> mustBeBoolean [
	"What the virtual machine sends where inlined control meets me: refused here, as Object's is, and
	never asked of the home, whose answer would choose a branch."
	^ Error signal: 'Non-boolean receiver of a conditional message'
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

{ #category : #testing }
RemoteStandIn >> acceptsActorMessage: aSelector [
	"What the runtime asks before each turn of an actor whose receiver I am (ActorMessage >> runOn:). No program has written it, so it costs no
	round trip where the answer is known: every class takes every message unless it has a method of its own for this question (one that
	replaces Object's isn't noticed here). That one is asked at the home, like any other. It protects nothing there: whoever has me can send the same message without an actor, and the home
	performs it. Who may do what is decided at the home (TESSERA §6.3)."
	| class |
	class := self class.
	(class lookupSelector: #acceptsActorMessage:) == (Object lookupSelector: #acceptsActorMessage:) ifTrue: [ ^ true ].
	^ class remoteForward: #acceptsActorMessage: arguments: { aSelector } to: self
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
