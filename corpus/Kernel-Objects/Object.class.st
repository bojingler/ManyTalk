"I am the abstract root of the class hierarchy (spec §1). My only direct subclasses are
ValueObject and IdentityObject and, on the branch TESSERA, the third root RemoteObject (ADR-T01
B.1, the decision T10; §1's wording for it is the administrator's); every application-visible
object belongs to exactly one branch and ordinary subclass creation cannot create another one.

The four entry points ==, =, hash and identityHash are primitives. For a value receiver they
are protected operations (§1.7.4): the runtime answers from the value descriptor and never
dispatches to a replaceable method, so an ordinary override of = or hash in a value class is
rejected before effect (§28.3). For values, == is representation identity and implies =; equal
values of different classes or representations are not == (§1.1). Identity classes may define additional equality within the
identity branch by overriding = and hash; == and identityHash stay protected everywhere.

Reflective access (instVarAt:, instVarAt:put:, basicAt:, basicAt:put:) goes through the access
barrier like every other access (ADR-002): a completed value and a read-only literal array
reject writes with ImmutableError, a runtime-protected object rejects access with
OwnershipError. basicResize: is the one structural mutation of an indexed object's own storage
(§4.13.4) and passes the same barrier.

The copy protocol is consistent with the two branches: IdentityObject copies are shallow copies
followed by postCopy — made inside Transaction atomic: for a receiver of region 0 or of a shared
region, which another execution may write and for which basicIsShared answers true (slice WS-K72,
D178), so that the copy is one consistent state —; a ValueObject is its own copy. deepCopy (slice
WS-L1a, D174 (3)) copies the receiver and each identity object the caller holds as its own that it
reaches, once each, through a map that keeps sharing and cycles (deepCopyIn:, deepCopyInto:,
deepCopySlotsIn:); whatever the caller does not hold as its own (isOwnedByCaller; slice WS-K73),
values, read-only objects, classes, methods and the protocol objects are their own deep copies,
but for a shared receiver, deep-copied from its snapshot (slice WS-K72). A stand-in of a remote
object it meets goes to its class's route (branch TESSERA, ADR-T01 D.11): a deeply immutable
remote object is copied in, a mutable one refused with DeepCopyRefused, which deepCopyIfRefused:
answers with its block. instVarNamed: and instVarNamed:put: are instVarAt: and instVarAt:put: by
name; assert: and assert:description: signal AssertionFailure outside SUnit.

Public become: (§28.5) is an optional facility ManyTalk does not provide: Object >> become:
is defined and refuses before effect with shouldNotImplement, an Error, so no identity is ever
swapped behind the ownership and synchronization rules (ADR-021 A.2, the staged-conformance
statement's row R-21.1-03; compatibility row 6); a parcel may provide it under its own ADR."
Class {
	#name : #Object,
	#superclass : nil,
	#category : 'Kernel-Objects'
}

{ #category : #comparing }
Object >> == anObject [
	"Answer whether the receiver and the argument are the same object (spec §1.1). For a value
	receiver the primitive answers representation identity: the same class with identical
	completed representations, so 1 == 1.0 and 0.0 == -0.0 are false while two separately built
	(1/2)s are identical (§1.2). Across the two branches it answers false."
	<primitive: #identityEqual>
	self primitiveFailed
]

{ #category : #comparing }
Object >> = anObject [
	"Semantic equality. For identity receivers the primitive answers identity equality unless
	the receiver's class overrides this method; for value receivers the primitive answers the
	descriptor-driven equality of §1.7.3 regardless of the method dictionary."
	<primitive: #semanticEqual>
	self primitiveFailed
]

{ #category : #comparing }
Object >> ~= anObject [
	^ (self = anObject) not
]

{ #category : #comparing }
Object >> ~~ anObject [
	^ (self == anObject) not
]

{ #category : #comparing }
Object >> hash [
	"The semantic hash (§1.7.5). Equal objects answer equal hashes. For a value this is the
	definitive hash cached at completion and equal to identityHash (§1.1)."
	<primitive: #semanticHash>
	self primitiveFailed
]

{ #category : #comparing }
Object >> identityHash [
	"The definitive identity hash (§2.2), stable across relocation and image save."
	<primitive: #identityHash>
	self primitiveFailed
]

{ #category : #accessing }
Object >> class [
	<primitive: #objectClass>
	self primitiveFailed
]

{ #category : #initialization }
Object >> initialize [
	"Sent by Behavior>>new to a fresh instance; subclasses override to set up state."
	^ self
]

{ #category : #accessing }
Object >> yourself [
	^ self
]

{ #category : #associating }
Object >> -> anObject [
	^ Association key: self value: anObject
]

{ #category : #testing }
Object >> isNil [
	^ false
]

{ #category : #testing }
Object >> notNil [
	^ true
]

{ #category : #testing }
Object >> ifNil: aBlock [
	^ self
]

{ #category : #testing }
Object >> ifNotNil: aBlock [
	^ aBlock cull: self
]

{ #category : #testing }
Object >> ifNil: nilBlock ifNotNil: notNilBlock [
	^ notNilBlock cull: self
]

{ #category : #testing }
Object >> isValue [
	self subclassResponsibility
]

{ #category : #testing }
Object >> isString [
	^ false
]

{ #category : #testing }
Object >> isSymbol [
	^ false
]

{ #category : #testing }
Object >> isNumber [
	^ false
]

{ #category : #testing }
Object >> isInteger [
	^ false
]

{ #category : #testing }
Object >> isCharacter [
	^ false
]

{ #category : #testing }
Object >> isArray [
	^ false
]

{ #category : #testing }
Object >> isBlock [
	^ false
]

{ #category : #testing }
Object >> isClass [
	^ false
]

{ #category : #testing }
Object >> isCollection [
	^ false
]

{ #category : #testing }
Object >> isStream [
	^ false
]

{ #category : #testing }
Object >> isIterable [
	"Whether the receiver honours the Iterable contract of ADR-010 (do: supplies its elements
	to a block); true for collections, value sequences and readable streams."
	^ false
]

{ #category : #testing }
Object >> isFloat [
	^ false
]

{ #category : #testing }
Object >> isDictionary [
	^ false
]

{ #category : #testing }
Object >> isEmptyOrNil [
	"Whether the receiver is nil or an empty collection; any other object is neither (Pharo's)."
	^ false
]

{ #category : #testing }
Object >> ifNotNil: notNilBlock ifNil: nilBlock [
	^ notNilBlock cull: self
]

{ #category : #testing }
Object >> isKindOf: aClass [
	^ self class == aClass or: [ self class inheritsFrom: aClass ]
]

{ #category : #testing }
Object >> isMemberOf: aClass [
	^ self class == aClass
]

{ #category : #testing }
Object >> respondsTo: aSymbol [
	^ self class canUnderstand: aSymbol
]

{ #category : #testing }
Object >> isReadOnly [
	"Answer whether writes to the receiver are rejected: completed values, literal arrays and
	other immutable-content identity objects (ADR-004)."
	<primitive: #objectIsReadOnly>
	self primitiveFailed
]

{ #category : #'message handling' }
Object >> perform: aSymbol [
	^ self perform: aSymbol withArguments: #()
]

{ #category : #'message handling' }
Object >> perform: aSymbol with: anObject [
	^ self perform: aSymbol withArguments: (Array with: anObject)
]

{ #category : #'message handling' }
Object >> perform: aSymbol with: firstObject with: secondObject [
	^ self perform: aSymbol withArguments: (Array with: firstObject with: secondObject)
]

{ #category : #'message handling' }
Object >> perform: aSymbol with: firstObject with: secondObject with: thirdObject [
	^ self perform: aSymbol withArguments: (Array with: firstObject with: secondObject with: thirdObject)
]

{ #category : #'message handling' }
Object >> perform: aSymbol withArguments: anArray [
	"Send aSymbol to the receiver with the elements of anArray as arguments; ordinary dynamic
	dispatch, so the effect is that of the method found."
	<primitive: #performWithArguments>
	^ self error: 'perform: argument count does not match the selector'
]

{ #category : #'message handling' }
Object >> doesNotUnderstand: aMessage [
	"The dispatch hook: the interpreter sends this when lookup fails. The value a handler
	resumes with becomes the value of the failed send."
	^ (MessageNotUnderstood new) message: aMessage; receiver: self; signal
]

{ #category : #assertions }
Object >> assert: aBlockOrBoolean [
	"Signal an AssertionFailure unless aBlockOrBoolean is true or a block answering true
	(Pharo's and VisualWorks'); TestCase's assert: signals its TestFailure instead."
	(self assertionHolds: aBlockOrBoolean) ifFalse: [ ^ AssertionFailure signal: 'Assertion failed' ]
]

{ #category : #assertions }
Object >> assert: aBlockOrBoolean description: aStringOrBlock [
	"As assert:, with aStringOrBlock — a String, or a block answering one, evaluated only when the
	assertion fails — as the failure's text."
	(self assertionHolds: aBlockOrBoolean) ifFalse: [
		^ AssertionFailure signal: (aStringOrBlock isBlock
			ifTrue: [ aStringOrBlock value ]
			ifFalse: [ aStringOrBlock ]) ]
]

{ #category : #'error handling' }
Object >> error: aString [
	^ Error new signal: aString
]

{ #category : #'error handling' }
Object >> subclassResponsibility [
	^ self error: 'This method is the responsibility of a subclass'
]

{ #category : #'error handling' }
Object >> shouldNotImplement [
	^ self error: 'This message is not appropriate for this object'
]

{ #category : #'error handling' }
Object >> primitiveFailed [
	^ self error: 'A primitive failed for an argument it does not accept'
]

{ #category : #'error handling' }
Object >> mustBeBoolean [
	^ self error: 'Non-boolean receiver of a conditional message'
]

{ #category : #reflection }
Object >> instVarAt: index [
	"Read the index-th named instance variable through the access barrier (§28.1)."
	<primitive: #instVarAt>
	^ SubscriptOutOfBounds signalFor: index
]

{ #category : #reflection }
Object >> instVarAt: index put: anObject [
	"Write the index-th named instance variable through the access barrier. Completed values,
	unfinished construction storage (§1.10) and read-only objects reject the write."
	<primitive: #instVarAtPut>
	^ SubscriptOutOfBounds signalFor: index
]

{ #category : #reflection }
Object >> instVarNamed: aString [
	"The named instance variable aString (a String or a Symbol) of the receiver, read as
	instVarAt: reads it, through the access barrier (§28.1); InvalidArgument when the receiver's
	class has no instance variable of that name."
	^ self instVarAt: (self indexOfInstVarNamed: aString)
]

{ #category : #reflection }
Object >> instVarNamed: aString put: anObject [
	"Store anObject into the named instance variable aString as instVarAt:put: does: a completed
	value and a read-only object refuse with ImmutableError (compatibility row 7)."
	^ self instVarAt: (self indexOfInstVarNamed: aString) put: anObject
]

{ #category : #reflection }
Object >> indexOfInstVarNamed: aString [
	"The index of the named instance variable aString, a String or a Symbol, compared as a String
	so that 'key' and #key name the same variable (a String is never = to a Symbol, §1.8)."
	| names |
	names := self class allInstanceVariableNames.
	1 to: names size do: [ :index | (names at: index) asString = aString asString ifTrue: [ ^ index ] ].
	^ InvalidArgument signal: self class name , ' has no instance variable named ' , aString asString printString
]

{ #category : #reflection }
Object >> isOwnedByCaller [
	"Whether the receiver is an identity object the calling execution holds as its own — one it
	may write as ordinary storage, the objects deepCopy copies (D174 (3); slice WS-K73), by the
	kind of its authority: an object of a region it owns, its process's or its actor's during a
	turn (§4.2, §14.1), even while a grant suspends it (lent, its read then faults); its fresh
	storage, which a structured child — a TaskScope fork, a parallel collection's callback, a
	member of a transaction's family — allocates in its invoker's region under its default
	allocation lease, or an allocation lease grants (§4.3, §4.21); or an object a write lease of
	its context covers whole (§4.15.4). False for a value, a read-only identity object, a class or
	a method, region 0's storage, a shared region's objects (§4.14.5), what a read-only lease
	admits and another execution's objects. A question, not an access: it never waits."
	<primitive: #objectIsOwned>
	self primitiveFailed
]

{ #category : #reflection }
Object >> basicIsShared [
	"Whether another execution may write the receiver's slots: an identity object of region 0 or of
	a shared region (§3.4.1, §4.14.5), each of whose slots is one shared access, linearizable on its
	own (slice WS-K72, D178). copy and deepCopy make such a receiver's copy inside Transaction
	atomic:. False for an immediate, a value, a read-only identity object, a class or a method, a
	runtime-protected capability (a SharedReference, a SharedRegion) and an object a process or an
	actor owns. Reads the header only — and, for a tag a shared region may hold, the tables — never
	the receiver's contents. A basic method, not to be overridden: a class's own answer would turn
	copy's transaction off or on for its instances."
	<primitive: #objectIsShared>
	self primitiveFailed
]

{ #category : #reflection }
Object >> basicAt: index [
	"Read an indexed slot (pointer, byte or word format) through the access barrier."
	<primitive: #basicAt>
	^ SubscriptOutOfBounds signalFor: index
]

{ #category : #reflection }
Object >> basicAt: index put: anObject [
	"Write an indexed slot through the access barrier; a read-only receiver rejects the write
	with ImmutableError, a byte slot rejects a non-byte with an error."
	<primitive: #basicAtPut>
	(index isInteger and: [ index between: 1 and: self basicSize ])
		ifTrue: [ ^ self error: 'Improper store into indexable object' ].
	^ SubscriptOutOfBounds signalFor: index
]

{ #category : #reflection }
Object >> basicSize [
	"The number of indexed slots; 0 for objects without indexed part."
	<primitive: #basicSize>
	^ 0
]

{ #category : #'structural mutation' }
Object >> basicResize: anInteger [
	"Change the number of indexed slots of the receiver, an owned, writable indexed identity
	object, in place: slots up to the new size keep their contents, new slots are nil (or 0)
	filled, slots beyond the new size cease to exist; identity, identity hash, class and region
	membership do not change. This is a structural mutation in the sense of spec §4.13.4: the
	receiver's layout version advances, a registered range that the operation cannot preserve
	(one reaching beyond the new size) is invalidated atomically, every other registration of
	the receiver is preserved or invalidated atomically, and the operation is rejected while a
	borrow covers the receiver. Read-only receivers (literal arrays, values) signal
	ImmutableError, protected receivers OwnershipError; forbidden inside a transaction."
	<primitive: #basicResize>
	anInteger isInteger ifFalse: [ ^ self error: 'the new size must be an Integer' ].
	anInteger < 0 ifTrue: [ ^ self error: 'the new size must not be negative' ].
	^ self error: self class name, ' cannot be resized to ', anInteger printString, ' indexed slots'
]

{ #category : #'system primitives' }
Object >> become: anObject [
	"Refused before effect (spec §28.5; ADR-021 A.2, row R-21.1-03): a public become: is an
	optional facility — reference substitution whose identity, hashing, ownership, native-handle
	and container behaviour must be defined separately — that ManyTalk does not provide. The
	receiver, the argument and every reference to them are as they were; StagedConformance
	current become answers #refused. A parcel may provide the facility under its own ADR (M10)."
	^ self shouldNotImplement
]

{ #category : #copying }
Object >> copy [
	self subclassResponsibility
]

{ #category : #copying }
Object >> shallowCopy [
	"A new object of the receiver's class whose slots refer to the same objects, allocated in
	the current allocation domain. A value answers itself. The slots of a receiver in region 0 or
	a shared region (basicIsShared) are read one at a time, each read atomic on its own (§3.2,
	§4.14.2): outside a transaction another execution's commit can land between two of them, so
	the copy may mix two states; inside Transaction atomic: it is one consistent view, a conflict
	running it again. copy and deepCopy make such a receiver's copy inside one (slice WS-K72,
	D178); shallowCopy alone does not."
	<primitive: #shallowCopy>
	self primitiveFailed
]

{ #category : #copying }
Object >> postCopy [
	^ self
]

{ #category : #copying }
Object >> deepCopy [
	"A copy of the receiver and, recursively, of each identity object the caller holds as its own
	(isOwnedByCaller) that it reaches, each copied once, so that the copy keeps the original's
	sharing and cycles (D174 (3); the parcel's veryDeepCopy is this, compatibility row P8). Values,
	read-only objects, classes and methods, region 0's and the shared regions' objects, another
	execution's objects and the protocol objects (SharedReference, Future, ActorReference, blocks)
	are answered as themselves: a value is its own copy, even one that embeds an identity object.
	The copies are allocated where copy allocates (§4.12.2). A value answers itself.
	Nothing it copies can change under it: the caller's own objects — owned, its fresh storage,
	borrowed exclusively — are written by no other execution, and while they are lent the barrier
	refuses the caller's reads. Only the receiver itself may be another's to write, a region-0 or
	shared region's object (basicIsShared): its deep copy is made from its snapshot, taken as copy
	takes it in one transaction, postCopy included, outside the transaction — the snapshot itself
	deep-copied in place, or a class's own deepCopyInto: run over it —, unless its class answers it
	as its own deep copy (IdentityObject >> deepCopy, the one test, and deepCopyOfSnapshot; slice
	WS-K72, D178)."
	^ self deepCopyIn: IdentityDictionary new
]

{ #category : #copying }
Object >> deepCopyIfRefused: aBlock [
	"The receiver's deepCopy, or, when a remote object it reaches cannot be copied as deepCopy
	promises (DeepCopyRefused; branch TESSERA, ADR-T01 D.11, the decisions T56 and T57), the value
	of aBlock, given the refusal when it takes an argument. A graph without stand-ins is never
	refused."
	^ [ self deepCopy ] on: DeepCopyRefused do: [ :refusal | refusal return: (aBlock cull: refusal) ]
]

{ #category : #copying }
Object >> deepCopyIn: copies [
	"The receiver as a referent of a deep copy: its copy in copies if it has one, a new one made
	by deepCopyInto: when the caller holds it as its own (isOwnedByCaller), else the receiver
	itself. A value answers itself."
	^ self
]

{ #category : #assertions }
Object >> assertionHolds: aBlockOrBoolean [
	"Whether the condition of an assertion is true: a Boolean, or a block answering one."
	aBlockOrBoolean == true ifTrue: [ ^ true ].
	aBlockOrBoolean == false ifTrue: [ ^ false ].
	^ aBlockOrBoolean value == true
]

{ #category : #printing }
Object >> printOn: aStream [
	| name |
	name := self class name.
	aStream nextPutAll: (name first isVowel ifTrue: [ 'an ' ] ifFalse: [ 'a ' ]).
	aStream nextPutAll: name
]

{ #category : #printing }
Object >> printString [
	"The builder is an immutable local (a binding block, ADR-004): created once, never
	rebound, released when the binding block completes."
	^ [ :builder | self printOn: builder. builder contents ] value: StringBuilder new
]

{ #category : #printing }
Object >> displayString [
	^ self printString
]

{ #category : #printing }
Object >> asString [
	^ self displayString
]

{ #category : #printing }
Object >> displayOn: aStream [
	aStream nextPutAll: self displayString
]

{ #category : #printing }
Object >> displayNl [
	"Show the receiver's displayString and a line end on the Transcript (Pharo's); answer the
	receiver."
	Transcript show: self displayString; cr
]

{ #category : #printing }
Object >> printStringLimitedTo: anInteger [
	"The receiver's printString cut to anInteger characters, followed by '...' where it was cut
	(Pharo's). The whole printString is built first."
	| text |
	text := self printString.
	text size <= anInteger ifTrue: [ ^ text ].
	^ (text copyFrom: 1 to: anInteger) , '...'
]
