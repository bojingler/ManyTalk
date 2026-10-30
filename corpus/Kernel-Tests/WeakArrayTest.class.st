"WeakArray's tests (ADR-023 A, F.2; slice WS-W1.1): the protocol — new:, with:..., withAll:, at:,
at:put:, size, do: over every slot, a copy weak like the original —, its lookups by identity,
nil's two cases (a fresh slot and a slot written nil, which reads as a cleared one does), every
store and constructor refusing a value of each kind before any change (the owner's decision D47),
identity objects of every kind held, lookups taking any object, the strong snapshots of its
derived collections, and the refused subclass and shape (A.6) in the run-time definition and in
ClassDefinitionReader (the boot planner and the Tonel reader refuse them in their Rust tests).
Every referent is held by the test: none asserts that one nothing else holds survives (A.4 item
2). Slice WS-W2.1 adds the clearing legs."
Class {
	#name : #WeakArrayTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #support }
WeakArrayTest >> elementsOf: aCollection [
	"What do: supplies, in order, as an Array."
	| supplied |
	supplied := OrderedCollection new.
	aCollection do: [ :each | supplied add: each ].
	^ supplied asArray
]

{ #category : #tests }
WeakArrayTest >> testTheProtocol [
	"new:, with:..., withAll:, at:, at:put:, size and do: — every slot in order, nil included (A.2,
	A.4 item 3) —; a single weak cell is WeakArray with: anObject, read with first."
	| a b array |
	a := WeakElementFixture number: 1.
	b := WeakElementFixture number: 2.
	array := WeakArray new: 3.
	self assert: array size equals: 3.
	self assert: (array allSatisfy: [ :each | each isNil ]).
	self assert: (array at: 1 put: a) == a.
	array at: 3 put: b.
	self assert: (array at: 1) == a.
	self assert: (array at: 2) isNil.
	self assert: (array at: 3) == b.
	self assert: (self elementsOf: array) equals: { a. nil. b }.
	self assert: WeakArray new size equals: 0.
	self assert: (WeakArray with: a) first == a.
	self assert: (self elementsOf: (WeakArray with: a with: b)) equals: { a. b }.
	self assert: (self elementsOf: (WeakArray withAll: { b. nil. a })) equals: { b. nil. a }.
	self assert: ((WeakArray withAll: (OrderedCollection with: a with: b)) at: 2) == b.
	self assert: array isCollection.
	self deny: array isArray.
	self assert: (array printString beginsWith: 'a WeakArray(a WeakElementFixture(1) nil').
	self should: [ array at: 4 ] raise: SubscriptOutOfBounds.
	self should: [ array at: 4 put: a ] raise: SubscriptOutOfBounds
]

{ #category : #tests }
WeakArrayTest >> testACopyIsAWeakArrayOfItsOwn [
	"copy alone answers my class, weak like me, with slots of its own (A.4 item 4)."
	| a array copy |
	a := WeakElementFixture number: 1.
	array := WeakArray with: a with: nil.
	copy := array copy.
	self assert: copy class == WeakArray.
	self deny: copy == array.
	self assert: (copy at: 1) == a.
	copy at: 2 put: a.
	self assert: (array at: 2) isNil.
	self should: [ copy at: 1 put: 3 ] raise: InvalidArgument.
	self assert: (copy at: 1) == a
]

{ #category : #tests }
WeakArrayTest >> testLookupsCompareByIdentity [
	"includes:, indexOf: and indexOf:ifAbsent: compare by == (A.3): an equal object that is not the
	referent itself is not found."
	| one equal array |
	one := OrderedCollection with: 1.
	equal := OrderedCollection with: 1.
	self assert: one = equal.
	array := WeakArray with: one.
	self assert: (array includes: one).
	self deny: (array includes: equal).
	self assert: (array indexOf: one) equals: 1.
	self assert: (array indexOf: equal) equals: 0.
	self assert: (array indexOf: equal ifAbsent: [ #absent ]) equals: #absent
]

{ #category : #tests }
WeakArrayTest >> testNilEmptiesASlot [
	"nil's two cases (A.3): a fresh slot reads nil, and nil is stored — with:, withAll: and at:put:
	take it —, emptying the slot, which then reads as a cleared one does (an array has positions,
	not a history); includes: nil finds an empty slot."
	| a array |
	a := WeakElementFixture number: 1.
	array := WeakArray with: a with: nil.
	self assert: (array at: 2) isNil.
	self assert: (array at: 1 put: nil) isNil.
	self assert: (array at: 1) isNil.
	self assert: (array includes: nil).
	self assert: (array indexOf: nil) equals: 1.
	self assert: (self elementsOf: array) equals: #(nil nil).
	self deny: ((WeakArray with: a) includes: nil).
	self assert: ((WeakArray withAll: #(nil)) at: 1) isNil
]

{ #category : #tests }
WeakArrayTest >> testEveryStoreAndConstructorRefusesAValue [
	"A value is refused at the store before any change (A.3, the owner's decision D47): at:put:,
	with:... and withAll: with an immediate, true or false, a String, a Symbol, a completed value, a
	value that embeds an identity object — InvalidArgument, the slots as they were."
	| held array refusal |
	held := WeakElementFixture number: 1.
	array := WeakArray with: held with: nil.
	WeakElementFixture valuesOfEveryKind do: [ :value |
		self should: [ array at: 1 put: value ] raise: InvalidArgument.
		self should: [ array at: 2 put: value ] raise: InvalidArgument.
		self assert: (array at: 1) == held.
		self assert: (array at: 2) isNil.
		self should: [ WeakArray with: value ] raise: InvalidArgument.
		self should: [ WeakArray with: held with: value ] raise: InvalidArgument.
		self should: [ WeakArray withAll: { held. value } ] raise: InvalidArgument.
		self should: [ WeakArray withAll: (OrderedCollection with: value) ] raise: InvalidArgument ].
	refusal := [ array at: 1 put: 3 ] on: InvalidArgument do: [ :e | e return: e messageText ].
	self assert: refusal equals: 'WeakArray refuses a value (an instance of SmallInteger): a value has no lifetime to end (ADR-023 A.3, D47)'
]

{ #category : #tests }
WeakArrayTest >> testSlotsHoldIdentityObjectsOfEveryKind [
	"Every identity object is held, whatever its region or kind (A.3)."
	| objects array |
	objects := WeakElementFixture identityObjectsOfEveryKind.
	array := WeakArray withAll: objects.
	objects doWithIndex: [ :each :index | self assert: (array at: index) == each ].
	self assert: (objects allSatisfy: [ :each | array includes: each ])
]

{ #category : #tests }
WeakArrayTest >> testLookupsTakeAnyObject [
	"A lookup takes any object and answers as for one never stored (D47): no value is found."
	| held array |
	held := WeakElementFixture number: 1.
	array := WeakArray with: held.
	WeakElementFixture valuesOfEveryKind do: [ :value |
		self deny: (array includes: value).
		self assert: (array indexOf: value) equals: 0 ].
	self assert: (array includes: held)
]

{ #category : #tests }
WeakArrayTest >> testDerivedCollectionsAreStrongSnapshots [
	"collect:, select:, reject:, copyFrom:to:, the concatenation, reversed and asArray answer
	Arrays, my species, which hold values too; copy alone answers a WeakArray (A.4 item 4)."
	| a b array |
	a := WeakElementFixture number: 1.
	b := WeakElementFixture number: 5.
	array := WeakArray with: a with: nil with: b.
	self assert: (array collect: [ :each | each isNil ifTrue: [ 0 ] ifFalse: [ each number ] ]) equals: #(1 0 5).
	self assert: (array collect: [ :each | each ]) class == Array.
	self assert: (array select: [ :each | each notNil ]) equals: { a. b }.
	self assert: (array select: [ :each | each notNil ]) class == Array.
	self assert: (array reject: [ :each | each isNil ]) equals: { a. b }.
	self assert: (array copyFrom: 2 to: 3) equals: { nil. b }.
	self assert: (array copyFrom: 2 to: 3) class == Array.
	self assert: array , #(7) equals: { a. nil. b. 7 }.
	self assert: array reversed equals: { b. nil. a }.
	self assert: array asArray equals: { a. nil. b }.
	self assert: array asArray class == Array.
	self assert: array species == Array.
	self assert: array copy class == WeakArray
]

{ #category : #tests }
WeakArrayTest >> testNoSubclassAndNoWeakShapeAreDefined [
	"A.6: WeakArray takes no subclass in M8 and #type #weak is refused until slice WS-W2.1, by the
	run-time definition (Behavior primDefine:, InvalidDeclaration before effect) and by
	ClassDefinitionReader (ParseError), with the texts the Tonel reader and the boot planner give
	(their Rust tests); nothing is defined."
	| name subclassRefusal shapeRefusal |
	name := WeakElementFixture freshClassName: 'W11WeakSub'.
	subclassRefusal := [ Behavior primDefine: { #name -> name. #superclass -> #WeakArray } ]
		on: InvalidDeclaration
		do: [ :e | e return: e messageText ].
	self assert: subclassRefusal equals: 'superclass: ' , (ClassDefinitionReader unsubclassableMessageFor: #WeakArray).
	self should: [ Behavior primDefine: { #name -> name. #superclass -> WeakArray. #type -> #variable } ] raise: InvalidDeclaration.
	shapeRefusal := [ Behavior primDefine: { #name -> name. #superclass -> #IdentityObject. #type -> #weak } ]
		on: InvalidDeclaration
		do: [ :e | e return: e messageText ].
	self assert: shapeRefusal equals: (ClassDefinitionReader unhandledShapeMessageFor: #weak).
	self should: [ ClassDefinitionReader read: 'Class { #name : #' , name , ', #superclass : #WeakArray }' ] raise: ParseError.
	self should: [ ClassDefinitionReader read: 'Class { #name : #' , name , ', #superclass : #IdentityObject, #type : #weak }' ] raise: ParseError.
	self deny: ((PackageManager definableTypesOf: #identity) includes: #weak).
	self deny: (Smalltalk includesKey: name).
	self assert: WeakArray subclasses isEmpty
]
