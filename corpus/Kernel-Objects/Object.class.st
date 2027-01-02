"I am the abstract root of the class hierarchy (spec §1). My only direct subclasses are
ValueObject, IdentityObject and the third root RemoteObject (ADR-T01 B.1, the decision T10; §1's wording for it is the administrator's); every application-visible
object belongs to exactly one branch and ordinary subclass creation cannot create another one.

Every object understands ==, ~~, =, ~=, hash and identityHash, and I define none of them (§1.7.4).
==, ~~, ~= and identityHash are operations of the runtime for every receiver: a send of one, through
super or perform: too, is answered before any lookup, no class defines one — both compilers refuse
such a method (#identityDefinition) and addSelector:withMethod: refuses to install one
(ProtectedSemanticsError) —, and canUnderstand: answers true where includesSelector: and
lookupSelector: find nothing. == is identity: the same object, or for two values the same class with
identical completed representations, which implies = (§1.1, §1.2); ~~ negates it, and ~= negates the
answer of =. = and hash are the runtime's for a value too: the descriptor or the privileged domain
decides (§1.7.3, §1.8), and no class of the value branch, nor I, may define them. An identity class
may define both to add an equality within the identity branch; IdentityObject holds the defaults,
identity and the identity hash. Such an = is activated only for two identity objects: = between an
identity object and a value, on either side, is false, and with a stand-in of a remote object on
either side it is == (§1.12).

Reflective access (instVarAt:, instVarAt:put:, basicAt:, basicAt:put:) goes through the access
barrier like every other access (ADR-002): a completed value, an array literal
among them, and a read-only Array reject writes with ImmutableError, a runtime-protected object rejects access with
OwnershipError. basicResize: is the one structural mutation of an indexed object's own storage
(§4.13.4) and passes the same barrier.

The copy protocol is consistent with the two branches: IdentityObject copies are shallow copies
followed by postCopy — made inside Transaction atomic: for a receiver of region 0 or of a shared
region, which another execution may write and for which basicIsShared answers true (slice WS-K72,
D178), so that the copy is one consistent state —; a ValueObject is its own copy. deepCopy (slice
WS-L1a, D174 (3); slice WS-K75, D180) copies the receiver and each object of a region it reaches —
the caller's own, region 0's and the shared regions' (basicIsInRegion) —, once each, through a map
that keeps sharing and cycles (DeepCopies, deepCopyIn:, deepCopyInto:, deepCopySlotsIn:), into the
caller's allocation domain, the whole graph read in one moment: inside one transaction once it
reaches an object another execution may write. Values, read-only objects, runtime-protected
storage and the protocol objects and facilities are their own deep copies. A stand-in of a remote
object it meets goes to its class's route (ADR-T01 D.11): a deeply immutable
remote object is copied in, a mutable one refused with DeepCopyRefused, which deepCopyIfRefused:
answers with its block. instVarNamed: and instVarNamed:put: are instVarAt: and instVarAt:put: by
name; assert: and assert:description: signal AssertionFailure outside SUnit.

Public become: (§28.5) is an optional facility ManyTalk does not provide: Object >> become:
is defined and refuses before effect with shouldNotImplement, an Error, so no identity is ever
swapped behind the ownership and synchronization rules (ADR-021 A.2, the staged-conformance
statement's row R-21.1-03; compatibility row 6); a parcel may provide it under its own ADR.

Finalizers (§28.4) are an optional capability that ManyTalk does not provide: whenUnreachableDo:
signals CapabilityUnavailable before effect (R-21.1-11)."
Class {
	#name : #Object,
	#superclass : nil,
	#category : 'Kernel-Objects'
}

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
	"A send with a literal block compiles to an identity test with nil, never reaching me (ADR-004's
	amendment of slice WS-K90); I run for a block held in a variable and for perform:."
	^ self
]

{ #category : #testing }
Object >> ifNotNil: aBlock [
	"A send with a literal block compiles to an identity test with nil, never reaching me (ADR-004's
	amendment of slice WS-K90); I run for a block held in a variable and for perform:."
	^ aBlock cull: self
]

{ #category : #testing }
Object >> ifNil: nilBlock ifNotNil: notNilBlock [
	"A send with a literal block compiles to an identity test with nil, never reaching me (ADR-004's
	amendment of slice WS-K90); I run for a block held in a variable and for perform:."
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
	"A send with a literal block compiles to an identity test with nil, never reaching me (ADR-004's
	amendment of slice WS-K90); I run for a block held in a variable and for perform:."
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
	"Answer whether writes to the receiver are rejected: completed values, array literals
	among them, and immutable-content identity objects (ADR-004, ADR-042)."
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
	^ self error: 'perform: takes a completed Symbol, and as many arguments as that has'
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
	unfinished construction storage (§1.10) and read-only objects reject the write, and protected
	runtime objects with ProtectedObjectError (§28.2)."
	<primitive: #instVarAtPut>
	^ SubscriptOutOfBounds signalFor: index
]

{ #category : #reflection }
Object >> instVarNamed: aString [
	"The named instance variable aString (a String or a Symbol) of the receiver, read as
	instVarAt: reads it, through the access barrier (§28.1); InvalidArgument when the receiver's
	class has no instance variable of that name. The variable is found and read in one step, so a
	change of the class's variables (§28.3) gives me another number and never another variable, as it
	may to a number that a program keeps for instVarAt:."
	^ self instVarNamed: aString at: 0
]

{ #category : #reflection }
Object >> instVarNamed: aString put: anObject [
	"Store anObject into the named instance variable aString as instVarAt:put: does: a completed
	value and a read-only object refuse with ImmutableError (compatibility row 7), a protected
	runtime object with ProtectedObjectError. Found and stored in one step, as instVarNamed: reads."
	^ self instVarNamed: aString at: 0 put: anObject
]

{ #category : #reflection }
Object >> instVarNamed: aString at: index [
	"instVarNamed: for one who knows that the variable had the number index (instVarAt:), 0 for
	none: where that number still has the name, it is that variable. So a loop over
	allInstanceVariableNames finds each, also in an object of a removed class with two variables
	of one name; by the name alone it is the one of the class nearest to the object's."
	<primitive: #instVarNamed>
	^ self instVarNamed: (self nameForInstVarNamed: aString) at: index
]

{ #category : #reflection }
Object >> instVarNamed: aString at: index put: anObject [
	"The store that instVarNamed:at: is the read of."
	<primitive: #instVarNamedPut>
	^ self instVarNamed: (self nameForInstVarNamed: aString) at: index put: anObject
]

{ #category : #reflection }
Object >> basicNamedSlotsAfter: aClassOrNil names: aBoolean [
	"What my instance variables hold, those alone that the classes below aClassOrNil declare, all for
	nil: a fresh Array in their order, and with true each after its name, a Symbol. Read in one step
	through the access barrier. A loop over the names that reads one after the other may have a change
	of my class (§28.3) between two of them: then a name means nothing, or another variable."
	<primitive: #namedSlots>
	^ InvalidArgument signal: 'basicNamedSlotsAfter:names: takes a class or nil'
]

{ #category : #reflection }
Object >> basicReplaceNamedSlots: someObjects by: others from: first to: last after: aClassOrNil [
	"someObjects, an Array, is what my instance variables held, those alone that the classes below
	aClassOrNil declare, all for nil (basicNamedSlotsAfter:names:), and others what is to take its place, known from
	first to last and not stored yet. Store each of these where its old one lies, in one step, through the access
	barrier, and answer true. So the place is found whatever its variable is called by now and wherever it
	stands, among the variables of aClassOrNil too if it is found nowhere else, for the change may have moved it up. An object that no variable holds any more is passed over: its variable was removed
	meanwhile, or somebody has stored something else. No variable is stored into twice: where a new object is itself an
	old one behind last, whose own turn would find it, nothing is stored yet, and the answer is false."
	<primitive: #namedSlotsReplace>
	^ InvalidArgument signal: 'basicReplaceNamedSlots:by:from:to:after: takes two Arrays of one size, two places in them, and a class or nil'
]

{ #category : #reflection }
Object >> nameForInstVarNamed: anObject [
	"What instVarNamed: takes for anObject, which is no String or Symbol: the String that it answers to
	asString. InvalidArgument where anObject is one already, for then my class has no variable of that
	name ('key' and #key name the same one)."
	| name |
	name := anObject asString.
	^ name == anObject
		ifTrue: [ InvalidArgument signal: self class name , ' has no instance variable named ' , name printString ]
		ifFalse: [ name ]
]

{ #category : #reflection }
Object >> basicIsInRegion [
	"Whether the receiver is an identity object of a region — region 0 (§3.4.1), a shared region
	(§4.14.5), or a region a process or an actor owns, any of its subdivisions (§4.2, §4.3, §14.1)
	—, whose slots an execution reads and writes under that region's rules: the objects deepCopy
	copies when it reaches them (D180; slice WS-K75). False for an immediate, a value, a read-only
	identity object (an Array asReadOnlyCopy answers, a descriptor) and runtime-protected storage (a class, a
	method, a context, a process, a future, a task scope, a SharedReference), which a deep copy
	answers as themselves. Whether the caller may read the receiver is not asked: a deep copy's
	read meets the barrier as any read does. Reads the header only, never the receiver's contents
	nor any table, and never waits. A basic method, not to be overridden."
	<primitive: #objectIsInRegion>
	self primitiveFailed
]

{ #category : #testing }
Object >> basicIsProtected [
	"Whether I am a protected runtime object (spec §28.2): one whose state or authority the runtime
	establishes, such as a future, a region, a lease, a block or a class. Of such an object no copy
	is made, no reflection stores into it, and its class has no basicNew (ProtectedObjectError).
	My class decides it, mine or one above. Not to be overridden."
	<primitive: #objectIsProtected>
	^ self primitiveFailed
]

{ #category : #reflection }
Object >> basicIsShared [
	"Whether another execution may write the receiver's slots: an identity object of region 0 or of
	a shared region (§3.4.1, §4.14.5), each of whose slots is one shared access, linearizable on its
	own (slice WS-K72, D178). copy makes such a receiver's copy inside Transaction atomic:, and a
	deep copy that reaches one reads its whole graph inside one transaction (D180). False for an
	immediate, a value, a read-only identity object, a class or a method, a runtime-protected
	capability (a SharedReference, a SharedRegion) and an object a process or an actor owns. Reads
	the header only — and, for a tag a shared region may hold, the tables — never the receiver's
	contents. A basic method, not to be overridden: a class's own answer would turn copy's
	transaction off or on for its instances."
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
	with ImmutableError, a protected runtime object with ProtectedObjectError (§28.2), a byte slot
	rejects a non-byte with an error."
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
	borrow covers the receiver. Read-only receivers (values, read-only Arrays) signal
	ImmutableError, protected receivers OwnershipError — among them an object of region 0, which
	every process may write, a shared region's object and a block closure, whose slots only the
	runtime writes —; forbidden inside a transaction. A growth back within the size the receiver
	was created with is performed in place; beyond it the receiver cannot grow."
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

{ #category : #finalization }
Object >> whenUnreachableDo: aCallable [
	"The registration of a finalizer, aCallable to run once nothing reaches me any more (§28.4).
	Finalizers are an optional capability that ManyTalk does not provide, so I refuse before effect,
	whatever I and aCallable are, inside a transaction as outside one: nothing is registered, and
	aCallable never runs. To release a resource, give it a close and send it in an ensure: block, or
	let an actor own the resource and terminate that actor."
	^ CapabilityUnavailable signal: 'finalizers are not provided: whenUnreachableDo: registers nothing'
]

{ #category : #copying }
Object >> copy [
	self subclassResponsibility
]

{ #category : #copying }
Object >> shallowCopy [
	"A new object of the receiver's class whose slots refer to the same objects, allocated in
	the current allocation domain. A value answers itself. The copy of a read-only object
	(isReadOnly) is a writable one. The slots of a receiver in region 0 or
	a shared region (basicIsShared) are read one at a time, each read atomic on its own (§3.2,
	§4.14.2): outside a transaction another execution's commit can land between two of them, so
	the copy may mix two states; inside Transaction atomic: it is one consistent view, a conflict
	running it again. copy makes such a receiver's copy inside one (slice WS-K72, D178), and a deep
	copy that reaches one reads its graph inside one (D180); shallowCopy alone does not.
	ProtectedObjectError where I am a protected runtime object (basicIsProtected, §28.2), before
	anything is looked at: the domain that the copy would go to, and me."
	<primitive: #shallowCopy>
	self primitiveFailed
]

{ #category : #copying }
Object >> postCopy [
	^ self
]

{ #category : #copying }
Object >> deepCopy [
	"A copy of the receiver and, recursively, of each object of a region it reaches (D174 (3) as
	the administrator's decision D180 amends it; slice WS-K75; the parcel's veryDeepCopy is this,
	compatibility row P8):
	- Reading suffices: every identity object the walk meets that the caller may read is copied,
	  once each, so that the copy keeps the original's sharing and cycles — the caller's own
	  objects, its fresh storage, what a lease lends it, read-only too, and region 0's and the
	  shared regions' objects (basicIsInRegion). An object the caller may not read fails the walk
	  as a read of it fails: OwnershipError, or AccessSuspended for an owner whose object is lent.
	- The copies go where the result goes: they are allocated where the caller allocates
	  (§4.12.2), allocateDuring: included, and are the caller's.
	- Answered as themselves, and never read: values (a value is its own copy, even one that
	  embeds an identity object), read-only objects, protected runtime objects (basicIsProtected:
	  classes, methods, blocks, processes, futures, regions, leases), and the classes whose
	  instances are their own deep copies (deepCopiesBySnapshot): the variables whose identity is
	  their meaning (DynamicBinding, ProcessLocal), the Kernel-Shared facilities and the system's
	  facilities (Smalltalk, Transcript).
	- Refused: a protected runtime object that is itself asked for its deep copy, with
	  ProtectedObjectError as copy is (§28.2). Only what the walk reaches is kept.
	- One moment: a graph of objects no other execution writes is walked outside any transaction;
	  once the walk is about to read an object another execution may write (basicIsShared), it
	  starts again inside one Transaction atomic:, and every read of the graph belongs to that
	  transaction (DeepCopies); while allocateDuring: selects a shared region it walks inside one
	  from the start. Such a deep copy behaves as a transaction does: it retries without bound
	  while other executions keep committing to what it read (no serial mode, ADR-019 B.9); an
	  exception escaping it arrives as its reconstruction, not resumable (§18.2, §18.3), or as a
	  TransactionFailure when its class declares no escape schema — so an application's Error
	  that a deepCopyInto: signals, caught with on:do: around the deep copy of an owned graph,
	  arrives as a TransactionFailure once the graph reaches a shared object; a Notification or a
	  Warning with no handler inside stays inside, its default action run there; and a class's own
	  deepCopyInto: runs inside the transaction, where I/O, actor requests and the other effects of
	  §16.6 are refused (TransactionEffectError), and may run more than once. Inside the caller's
	  transaction the walk is part of it.
	- A limit: aSharedRegion allocateDuring: [ anOwnedGraph deepCopy ] raises BoundaryViolation —
	  the walk's map and a shallow copy, allocated in the shared region, would hold the caller's
	  own objects (§4.14.5), as copy of such an object fails there.
	A value answers itself; IdentityObject >> deepCopy walks."
	^ self
]

{ #category : #copying }
Object >> deepCopyIfRefused: aBlock [
	"The receiver's deepCopy, or, when a remote object it reaches cannot be copied as deepCopy
	promises (DeepCopyRefused; ADR-T01 D.11, the decisions T56 and T57), the value
	of aBlock, given the refusal when it takes an argument. A graph without stand-ins is never
	refused."
	^ [ self deepCopy ] on: DeepCopyRefused do: [ :refusal | refusal return: (aBlock cull: refusal) ]
]

{ #category : #copying }
Object >> deepCopyIn: copies [
	"The receiver as a referent of a deep copy, copies the walk's map (DeepCopies): a value answers
	itself; IdentityObject >> deepCopyIn: decides for an identity object."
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
