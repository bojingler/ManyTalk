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
followed by postCopy; a ValueObject is its own copy.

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
	the current allocation domain. A value answers itself."
	<primitive: #shallowCopy>
	self primitiveFailed
]

{ #category : #copying }
Object >> postCopy [
	^ self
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
