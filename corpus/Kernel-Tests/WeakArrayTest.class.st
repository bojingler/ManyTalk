"WeakArray's tests (ADR-023 A, F.2; slice WS-W1.1): the protocol — new:, with:..., withAll:, at:,
at:put:, size, do: over every slot, a copy weak like the original —, its lookups by identity,
nil's two cases (a fresh slot and a slot written nil, which reads as a cleared one does), every
store and constructor refusing a value of each kind before any change (the owner's decision D47),
identity objects of every kind held, lookups taking any object, the strong snapshots of its
derived collections, and the refused subclass (A.6) in the run-time definition and in
ClassDefinitionReader (the boot planner and the Tonel reader refuse it in their Rust tests). No
test asserts that a referent nothing else holds survives (A.4 item 2) but where M8's runtime holds
strongly. Slice WS-W2.1 adds the clearing legs (B.2, B.3, C.5): after RuntimeDiagnostics
collectGarbage a referent only a returned helper's frame made is gone from a private array and its
copy and every referent something else reaches is kept; the store primitives refuse a value by its
header's branch, a value whose class redefines isValue included; #type #weak is admitted without
named instance variables; and the strong holds keep what nothing else reaches — region 0
(WeakElementFixture's boot-time array), a shared region, a region a borrow lends, a lease's fresh
storage while the lease lives, an owner inside Transaction atomic: —, the private hold clearing
it once the lend, the lease or the transaction has ended."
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
	self assert: (self elementsOf: array) equals: #(nil nil) asArray.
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
	self assert: (array collect: [ :each | each isNil ifTrue: [ 0 ] ifFalse: [ each number ] ]) equals: #(1 0 5) asArray.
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
WeakArrayTest >> testNoSubclassButTheWeakShapeIsDefined [
	"A.6: WeakArray takes no subclass in M8, by the run-time definition (Behavior primDefine:,
	InvalidDeclaration before effect) and by ClassDefinitionReader (ParseError), with the texts
	the Tonel reader and the boot planner give (their Rust tests); since slice WS-W2.1 #type #weak
	is admitted — WeakArray's own shape, Behavior >> instanceShape #weak — for an identity class
	without named instance variables, its own or inherited, and refused with them; nothing is
	defined but the weak class, whose instances are weak like mine and refuse values."
	| name subclassRefusal ownRefusal inheritedRefusal weak instance |
	self assert: WeakArray instanceShape equals: #weak.
	name := WeakElementFixture freshClassName: 'W11WeakSub'.
	subclassRefusal := [ Behavior primDefine: { #name -> name. #superclass -> #WeakArray } ]
		on: InvalidDeclaration
		do: [ :e | e return: e messageText ].
	self assert: subclassRefusal equals: 'superclass: ' , (ClassDefinitionReader unsubclassableMessageFor: #WeakArray).
	self should: [ Behavior primDefine: { #name -> name. #superclass -> WeakArray. #type -> #variable } ] raise: InvalidDeclaration.
	self should: [ ClassDefinitionReader read: 'Class { #name : #' , name , ', #superclass : #WeakArray }' ] raise: ParseError.
	self deny: (Smalltalk includesKey: name).
	self assert: WeakArray subclasses isEmpty.
	ownRefusal := [ Behavior primDefine: { #name -> name. #superclass -> #IdentityObject. #type -> #weak. #instVars -> #(#strong) } ]
		on: InvalidDeclaration
		do: [ :e | e return: e messageText ].
	self assert: ownRefusal equals: ClassDefinitionReader weakInstanceVariablesMessage.
	inheritedRefusal := [ Behavior primDefine: { #name -> name. #superclass -> #WeakElementFixture. #type -> #weak } ]
		on: InvalidDeclaration
		do: [ :e | e return: e messageText ].
	self assert: inheritedRefusal equals: ClassDefinitionReader weakInstanceVariablesMessage.
	self should: [ ClassDefinitionReader read: 'Class { #name : #' , name , ', #superclass : #IdentityObject, #type : #weak, #instVars : [ ''strong'' ] }' ] raise: ParseError.
	self assert: (ClassDefinitionReader read: 'Class { #name : #' , name , ', #superclass : #IdentityObject, #type : #weak }') type equals: #weak.
	self assert: ((PackageManager definableTypesOf: #identity) includes: #weak).
	self deny: ((PackageManager definableTypesOf: #value) includes: #weak).
	self assert: (PackageManager shapeOfType: #weak) equals: #weak.
	weak := Behavior primDefine: { #name -> name. #superclass -> #IdentityObject. #type -> #weak }.
	self assert: weak instanceShape equals: #weak.
	instance := weak basicNew: 2.
	self assert: instance basicSize equals: 2.
	self assert: (instance basicAt: 1) isNil.
	self should: [ instance basicAt: 1 put: 3 ] raise: InvalidArgument.
	self assert: (instance basicAt: 1 put: instance) == instance.
	self deny: (Smalltalk includesKey: name)
]

{ #category : #support }
WeakArrayTest >> storeTransientAt: index in: aWeakArray [
	"Stores into slot index a fresh fixture that nothing but aWeakArray reaches once this frame has
	returned (ADR-023 C.5: a frame's temporaries hold their objects, a returned frame's nothing).
	With candidacy off (WeakArrayTest class >> withoutSpeculation:)."
	WeakArrayTest withoutSpeculation: [ aWeakArray at: index put: (WeakElementFixture number: 1000 + index) ]
]

{ #category : #support }
WeakArrayTest >> storeTransientAt: index in: aWeakArray heldBy: aHolder [
	"Stores into slot index a fresh fixture that slot 1 of aHolder holds too, until the test lets
	go of it: aWeakArray alone reaches it then. With candidacy off."
	WeakArrayTest withoutSpeculation: [
		| element |
		element := WeakElementFixture number: 1000 + index.
		aHolder at: 1 put: element.
		aWeakArray at: index put: element ]
]

{ #category : #support }
WeakArrayTest >> collectionHolding: anInteger [
	"A fresh OrderedCollection holding a fresh fixture of number anInteger, which nothing else
	reaches once the collection lets go of it; made with candidacy off."
	^ WeakArrayTest withoutSpeculation: [ OrderedCollection with: (WeakElementFixture number: anInteger) ]
]

{ #category : #support }
WeakArrayTest class >> withoutSpeculation: aBlock [
	"aBlock's value, with restricted Level 0's candidacy off for its extent (RuntimeDiagnostics
	withoutLevelZeroDo:, a reference execution like any other): under manytalk --level0 the result
	of a speculative attempt stays in its owner's attempt table until the owner's next candidate
	send after the issuing frame has returned (ADR-022 D.5's lazy sweep), a root like any other, so
	an object a clearing leg drops is made where no attempt holds it. Without the flag it evaluates
	aBlock."
	^ RuntimeDiagnostics withoutLevelZeroDo: aBlock
]

{ #category : #support }
WeakArrayTest class >> weakArrayWithTransient [
	"A WeakArray, in the current allocation domain, whose slot holds a fresh fixture that it alone
	reaches once this frame has returned; made with candidacy off."
	^ self withoutSpeculation: [ WeakArray with: (WeakElementFixture number: 77) ]
]

{ #category : #support }
WeakArrayTest class >> fillUnderLease: aLease flag: aFlag log: aLog [
	"The lease leg's child (ADR-023 C.3 b): under aLease, a WeakArray whose referent only it
	reaches — fresh storage of the lease —; then it logs #stored, waits for the test's collection
	(cell 1 of aFlag set), logs whether its slot kept the referent, and answers the array. Class
	side, so that the child captures no test case (ADR-018 B.4)."
	| array |
	array := aLease allocateDuring: [ WeakArrayTest weakArrayWithTransient ].
	aLog at: 1 put: #stored.
	[ (aFlag at: 1) = 0 ] whileTrue: [ Processor yield ].
	aLog at: 2 put: (array at: 1) notNil.
	^ array
]

{ #category : #tests }
WeakArrayTest >> testACollectionClearsAReferentNothingElseReaches [
	"W2.1 (ADR-023 B.2, B.3; A.4 items 1 and 2): in the test's own region — private, lent by
	nothing, its owner outside any transaction — RuntimeDiagnostics collectGarbage clears the slot
	of a referent that only the array reached, made by a helper whose frame has returned, and
	keeps every referent something else reaches: the test's temporaries, a region-0 object, an
	object a strong collection holds; the cleared slot reads nil, as one written nil does, through
	every later collection until a store; RuntimeDiagnostics weakReferences counts the clear, read
	before the referent exists, since a collection may fall anywhere after it (the parallel
	executor, MANYTALK_GC_STRESS)."
	| before held strongly array |
	before := RuntimeDiagnostics weakReferences first.
	held := WeakElementFixture number: 1.
	strongly := self collectionHolding: 2.
	array := WeakArray new: 5.
	array at: 1 put: held.
	self storeTransientAt: 2 in: array.
	array at: 3 put: Transcript.
	array at: 4 put: strongly first.
	RuntimeDiagnostics collectGarbage.
	self assert: (array at: 1) == held.
	self assert: (array at: 2) isNil.
	self assert: (array at: 3) == Transcript.
	self assert: (array at: 4) == strongly first.
	self assert: (array at: 5) isNil.
	self assert: RuntimeDiagnostics weakReferences first > before.
	self assert: (self elementsOf: array) equals: { held. nil. Transcript. strongly first. nil }.
	RuntimeDiagnostics collectGarbage.
	self assert: (array at: 2) isNil.
	strongly removeFirst.
	RuntimeDiagnostics collectGarbage.
	self assert: (array at: 4) isNil.
	self assert: (array at: 1) == held.
	array at: 2 put: held.
	RuntimeDiagnostics collectGarbage.
	self assert: (array at: 2) == held
]

{ #category : #tests }
WeakArrayTest >> testACopyClearsOnItsOwn [
	"A copy is weak like its original (A.4 item 4): a referent both reach only weakly is cleared in
	both by one collection, a referent the test holds kept in both."
	| held array copy |
	held := WeakElementFixture number: 1.
	array := WeakArray new: 2.
	array at: 1 put: held.
	self storeTransientAt: 2 in: array.
	copy := array copy.
	RuntimeDiagnostics collectGarbage.
	self assert: { array at: 1. copy at: 1 } equals: { held. held }.
	self assert: (array at: 2) isNil.
	self assert: (copy at: 2) isNil
]

{ #category : #tests }
WeakArrayTest >> testTheStorePrimitivesRefuseAValueByItsBranch [
	"D47 in the runtime (slice WS-W2.1): basicAt:put: on a weak object refuses every value but nil —
	an immediate, true, false, a String, a Symbol, a completed value, one embedding an identity
	object — with InvalidArgument before any change, decided by the object's header branch, so that
	reflection places no value where at:put: refuses one, and a value whose class redefines isValue
	is refused by at:put: too; instVarAt:put: writes no slot of a weak object, which names none;
	nil and identity objects are stored."
	| held array disguised textRefusal disguisedRefusal |
	held := WeakElementFixture number: 1.
	array := WeakArray with: held with: nil.
	WeakElementFixture valuesOfEveryKind do: [ :value |
		self should: [ array basicAt: 1 put: value ] raise: InvalidArgument.
		self should: [ array basicAt: 2 put: value ] raise: InvalidArgument.
		self assert: (array at: 1) == held.
		self assert: (array at: 2) isNil ].
	textRefusal := [ array basicAt: 1 put: 'text' ] on: InvalidArgument do: [ :e | e return: e messageText ].
	self assert: textRefusal equals: 'WeakArray refuses a value (an instance of String): a value has no lifetime to end (ADR-023 A.3, D47)'.
	disguised := WeakDisguisedValue number: 5.
	self deny: disguised isValue.
	self should: [ array at: 2 put: disguised ] raise: InvalidArgument.
	self should: [ array basicAt: 2 put: disguised ] raise: InvalidArgument.
	self should: [ WeakArray with: disguised ] raise: InvalidArgument.
	self should: [ (WeakIdentitySet new) add: disguised ] raise: InvalidArgument.
	self assert: (array at: 2) isNil.
	disguisedRefusal := [ array at: 2 put: disguised ] on: InvalidArgument do: [ :e | e return: e messageText ].
	self assert: disguisedRefusal equals: 'WeakArray refuses a value (an instance of WeakDisguisedValue): a value has no lifetime to end (ADR-023 A.3, D47)'.
	self assert: (array basicAt: 2 put: held) == held.
	self assert: (array basicAt: 2 put: nil) isNil.
	self assert: (array basicAt: 2 put: Object) == Object description: 'a class is an identity object'.
	self should: [ array instVarAt: 1 put: held ] raise: SubscriptOutOfBounds.
	self should: [ array instVarAt: 1 put: 3 ] raise: SubscriptOutOfBounds.
	self assert: (array at: 1) == held
]

{ #category : #tests }
WeakArrayTest >> testRegionZeroHoldsStrongly [
	"C.2 (ADR-023 B.2): a WeakArray of region 0 — WeakElementFixture's, made by its class-side
	initialize at boot — keeps a referent that nothing else reaches through the image's save and
	load and every collection: a clear would be a write no orec records."
	| array |
	array := WeakElementFixture regionZeroArray.
	RuntimeDiagnostics collectGarbage.
	self assert: (array at: 1) notNil.
	self assert: (array at: 1) number equals: 0.
	self assert: ((RuntimeDiagnostics ownerOf: array) at: 1) equals: #image
]

{ #category : #tests }
WeakArrayTest >> testASharedRegionHoldsStrongly [
	"C.2: a WeakArray allocated in a shared region keeps a referent of the region that nothing else
	reaches through a forced collection (ADR-023 B.2: its readers validate against orecs a clear
	would not bump)."
	| shared array |
	shared := SharedRegion create.
	array := shared allocateDuring: [ WeakArrayTest weakArrayWithTransient ].
	self assert: ((RuntimeDiagnostics ownerOf: array) at: 1) equals: #shared.
	RuntimeDiagnostics collectGarbage.
	self assert: (array at: 1) notNil.
	self assert: (array at: 1) number equals: 77
]

{ #category : #tests }
WeakArrayTest >> testALentRegionHoldsStronglyWhileItIsLent [
	"C.3 b (ADR-023 B.2): while a borrow lends the region of a WeakArray, a forced collection keeps
	a referent that nothing else reaches — the borrower's reads of lent storage are explained by
	one state —; once the borrow has returned with its child, the next collection clears it. A
	holder of the test's own keeps the referent until the borrow is in place, since a read-only
	lend admits no store and a collection may fall anywhere before it (the parallel executor,
	MANYTALK_GC_STRESS)."
	| region array holder flag |
	region := OwnedRegion create.
	array := region allocateDuring: [ WeakArray new: 1 ].
	holder := Array new: 1.
	self storeTransientAt: 1 in: array heldBy: holder.
	flag := SharedStorage size: 1 initial: 0.
	TaskScope run: [ :scope |
		scope
			fork: [ [ (flag at: 1) = 0 ] whileTrue: [ Processor yield ]. #returned ]
			under: (BorrowRequest readOnly: region control wholeRegionFootprint).
		holder at: 1 put: nil.
		RuntimeDiagnostics collectGarbage.
		self assert: (array at: 1) notNil.
		flag at: 1 put: 1.
		scope join ].
	RuntimeDiagnostics collectGarbage.
	self assert: (array at: 1) isNil
]

{ #category : #tests }
WeakArrayTest >> testALeasesFreshStorageHoldsStronglyWhileTheLeaseLives [
	"C.3 b (ADR-023 B.2): a WeakArray a child allocates under an allocation lease — fresh storage
	of the lease's destination, lent while the lease lives — keeps its referent through the test's
	forced collection, which the child observes; once the lease has returned with the child's
	settlement, the array is the destination's, and the next collection clears what nothing else
	reaches."
	| region flag log array |
	region := OwnedRegion create.
	flag := SharedStorage size: 1 initial: 0.
	log := SharedStorage size: 2 initial: nil.
	array := TaskScope run: [ :scope |
		| grower |
		grower := scope
			fork: [ :authority | WeakArrayTest fillUnderLease: (authority allocationNamed: #growth) flag: flag log: log ]
			under: (AllocationRequest into: region named: #growth).
		[ (log at: 1) isNil ] whileTrue: [ Processor yield ].
		RuntimeDiagnostics collectGarbage.
		flag at: 1 put: 1.
		scope join.
		grower value ].
	self assert: (log at: 2) description: 'the lease kept the referent'.
	RuntimeDiagnostics collectGarbage.
	self assert: (array at: 1) isNil
]

{ #category : #tests }
WeakArrayTest >> testAnOwnerInsideATransactionHoldsStrongly [
	"C.3 a (ADR-023 B.2): while its owner is inside a transaction attempt, a WeakArray keeps the
	attempt's own allocation, which only it reaches, through a forced collection, and so a referent
	the attempt read before the collection is still there after it (§16.3); once the transaction
	has committed, the next collection clears it."
	| array kept |
	array := WeakArray new: 1.
	kept := Transaction atomic: [
		self storeTransientAt: 1 in: array.
		RuntimeDiagnostics collectGarbage.
		(array at: 1) notNil ].
	self assert: kept.
	RuntimeDiagnostics collectGarbage.
	self assert: (array at: 1) isNil
]
