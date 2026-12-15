"The Object, Behavior, BlockClosure and Character selectors slice WS-L1a adds (library audit
section 7, L1a): Object's tests, ifNotNil:ifNil: and printing; deepCopy (D174 (3), D180), which
copies the objects of a region it reaches once each, keeping sharing and cycles, and answers
values, read-only objects, classes and blocks as themselves, outside a transaction and inside one;
the named
instance variables; the assertions outside SUnit (AssertionFailure); and the class metadata of
Behavior and ClassDescription, region 0's, which every caller may read (§28.4). DeepCopyTest holds
deepCopy's further pins: the hashed collections, the referents of other regions and the objects
answered as themselves."
Class {
	#name : #ObjectProtocolTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
ObjectProtocolTest >> testTestingSelectors [
	self deny: 3 isFloat.
	self assert: 3.0 isFloat.
	self deny: nil isFloat.
	self assert: Dictionary new isDictionary.
	self deny: Set new isDictionary.
	self assert: nil isEmptyOrNil.
	self assert: '' isEmptyOrNil.
	self assert: #() isEmptyOrNil.
	self assert: OrderedCollection new isEmptyOrNil.
	self deny: #(1) isEmptyOrNil.
	self deny: 3 isEmptyOrNil
]

{ #category : #tests }
ObjectProtocolTest >> testIfNotNilIfNil [
	self assert: 4 equals: (3 ifNotNil: [ :x | x + 1 ] ifNil: [ 0 ]).
	self assert: 0 equals: (nil ifNotNil: [ :x | x + 1 ] ifNil: [ 0 ]).
	self assert: 5 equals: (3 ifNotNil: [ 5 ] ifNil: [ 0 ])
]

{ #category : #tests }
ObjectProtocolTest >> testTheIfNilFamilySentAndInlinedAgree [
	"Since slice WS-K90 the ifNil: family with literal blocks compiles to an identity test with nil
	(ADR-004's amendment): Object's and UndefinedObject's methods are reached by a send — a block
	held in a variable, perform: — and answer what the inlined tests answer, for nil, an immediate,
	a value, a boxed Float and an identity object; the inlined form evaluates its receiver once."
	| nilArm notNilArm bareArm stream |
	nilArm := [ #none ].
	notNilArm := [ :x | x ].
	bareArm := [ #some ].
	{ nil. 3. 'text'. 2.5. OrderedCollection new. #symbol } do: [ :each |
		self assert: (each ifNil: nilArm) == (each ifNil: [ #none ]).
		self assert: (each ifNotNil: notNilArm) == (each ifNotNil: [ :x | x ]).
		self assert: (each ifNotNil: bareArm) == (each ifNotNil: [ #some ]).
		self assert: (each ifNil: nilArm ifNotNil: notNilArm) == (each ifNil: [ #none ] ifNotNil: [ :x | x ]).
		self assert: (each ifNil: nilArm ifNotNil: bareArm) == (each ifNil: [ #none ] ifNotNil: [ #some ]).
		self assert: (each ifNotNil: notNilArm ifNil: nilArm) == (each ifNotNil: [ :x | x ] ifNil: [ #none ]).
		self assert: (each perform: #ifNil: with: nilArm) == (each ifNil: [ #none ]).
		self assert: (each perform: #ifNotNil:ifNil: with: bareArm with: nilArm) == (each ifNotNil: [ #some ] ifNil: [ #none ]) ].
	self assert: #none equals: (nil ifNil: nilArm).
	self assert: 3 equals: (3 ifNil: nilArm).
	self assert: (nil ifNotNil: notNilArm) isNil.
	self assert: (nil ifNotNil: [ :x | x ]) isNil.
	stream := ReadStream on: #(1 nil 3).
	self assert: 1 equals: (stream next ifNil: [ 0 ] ifNotNil: [ :x | x ]).
	self assert: 0 equals: (stream next ifNil: [ 0 ] ifNotNil: [ :x | x ]).
	self assert: 3 equals: (stream next ifNotNil: [ :x | x ] ifNil: [ 0 ]).
	self assert: stream atEnd
]

{ #category : #tests }
ObjectProtocolTest >> testTheNilIdentityTestOfEveryKindOfOperand [
	"== and ~~ against nil (slice WS-K90: the inlined ifNil: family's test; a send of == unless the
	words are equal): nil against itself, the
	immediates, values, identity objects and classes on either side, and UndefinedObject basicNew —
	construction storage that prints as nil and answers isNil, but is not nil's representation
	(§1.1) —, which an inlined ifNil: therefore takes for a non-nil receiver, as an inlined ifTrue:
	takes True basicNew for a non-Boolean (ADR-004's amendment of slice WS-K90)."
	| storage |
	self assert: nil == nil.
	self deny: nil ~~ nil.
	{ 3. -1. $a. 2.5. 1.0e300. 'text'. #symbol. 3 / 4. OrderedCollection new. Object. UndefinedObject. true } do: [ :each |
		self deny: each == nil.
		self deny: nil == each.
		self assert: each ~~ nil.
		self assert: nil ~~ each ].
	storage := UndefinedObject basicNew.
	self deny: storage == nil.
	self deny: nil == storage.
	self assert: storage ~~ nil.
	self assert: storage isNil.
	self assert: (storage ifNil: [ #nil ]) == storage.
	self assert: #notNil equals: (storage ifNil: [ #nil ] ifNotNil: [ :x | #notNil ]).
	self assert: #nil equals: (storage perform: #ifNil: with: [ #nil ])
]

{ #category : #tests }
ObjectProtocolTest >> testAnOverrideOfIdentityIsWhatBothExecutorsSend [
	"The review of slice WS-K90: a class overriding == and ~~. The inlined ifNil: family tests x == nil
	with the special selector, whose fast path answers equal words and two immediates only, so any
	other operand pair is a send of == — under the reference executor and in compiled code alike —,
	which reaches the override: the inlined test takes such an object for nil. Where the JIT runs (the
	suite's runs under --parallel --jit on) the report is compiled at its first activation; the
	repetitions run it with its sends' caches warm."
	| expected |
	expected := { true. false. false. true. #nilArm. true. true. true }.
	1 to: 2000 do: [ :i | self assert: expected equals: IdentityOverrideFixture report ]
]

{ #category : #tests }
ObjectProtocolTest >> testPrinting [
	self assert: '3' equals: (3 printStringLimitedTo: 2).
	self assert: '#(1 2 3 4 5 6 7 8 9 ...' equals: ((1 to: 100) asArray printStringLimitedTo: 20).
	self assert: 3 equals: 3 displayNl
]

{ #category : #tests }
ObjectProtocolTest >> testDeepCopyCopiesTheCallersObjects [
	| original copy |
	original := OrderedCollection with: (OrderedCollection with: 1 with: 2) with: (Set with: 3).
	copy := original deepCopy.
	self deny: copy == original.
	self assert: 2 equals: copy size.
	self deny: copy first == original first.
	self assert: original first equals: copy first.
	self deny: copy last == original last.
	self assert: 1 equals: copy last size.
	self assert: (copy last includes: 3).
	copy first add: 9.
	self assert: 2 equals: original first size
]

{ #category : #tests }
ObjectProtocolTest >> testDeepCopyKeepsSharingAndCycles [
	| shared array set copy |
	shared := OrderedCollection with: 1.
	set := IdentitySet new.
	array := Array new: 4.
	array at: 1 put: array; at: 2 put: shared; at: 3 put: shared; at: 4 put: set.
	set add: array.
	copy := array deepCopy.
	self assert: (copy at: 1) == copy.
	self assert: (copy at: 2) == (copy at: 3).
	self deny: (copy at: 2) == shared.
	self assert: ((copy at: 4) includes: copy).
	self deny: ((copy at: 4) includes: array)
]

{ #category : #tests }
ObjectProtocolTest >> testDeepCopyCopiesADictionarysKeysAndValues [
	| original copy |
	original := Dictionary new.
	original at: #a put: (OrderedCollection with: 1).
	copy := original deepCopy.
	self assert: (copy at: #a) equals: (original at: #a).
	self deny: (copy at: #a) == (original at: #a)
]

{ #category : #tests }
ObjectProtocolTest >> testDeepCopyAnswersValuesReadOnlyObjectsClassesAndBlocksAsThemselves [
	| point literal holder copy |
	point := 3 @ 4.
	literal := #(1 2).
	self assert: point deepCopy == point.
	self assert: literal deepCopy == literal.
	self assert: OrderedCollection deepCopy == OrderedCollection.
	self assert: 3 deepCopy == 3.
	holder := Array with: Object with: literal with: [ 1 ] with: point.
	copy := holder deepCopy.
	self deny: copy == holder.
	self assert: (copy at: 1) == Object.
	self assert: (copy at: 2) == literal.
	self assert: (copy at: 3) == (holder at: 3).
	self assert: (copy at: 4) == point.
	self assert: OrderedCollection new basicIsInRegion.
	self deny: Object basicIsInRegion.
	self deny: literal basicIsInRegion.
	self deny: point basicIsInRegion.
	self deny: 3 basicIsInRegion
]

{ #category : #tests }
ObjectProtocolTest >> testDeepCopyInsideATransaction [
	| original copy |
	original := OrderedCollection with: (OrderedCollection with: 1).
	copy := Transaction atomic: [ original deepCopy ].
	self deny: copy == original.
	self deny: copy first == original first.
	self assert: 1 equals: copy first first
]

{ #category : #tests }
ObjectProtocolTest >> testInstVarNamed [
	| error |
	self assert: 3 equals: ((3 -> 4) instVarNamed: 'key').
	self assert: 4 equals: ((3 -> 4) instVarNamed: #value).
	error := Error new.
	error instVarNamed: 'messageText' put: 'set by name'.
	self assert: 'set by name' equals: error messageText.
	self should: [ error instVarNamed: 'nonesuch' ] raise: InvalidArgument
]

{ #category : #tests }
ObjectProtocolTest >> testAssertionsOutsideSUnit [
	self assert: 3 equals: (3 assert: true).
	self assert: 3 equals: (3 assert: [ true ]).
	self should: [ 3 assert: false ] raise: AssertionFailure.
	self should: [ 3 assert: [ 1 > 2 ] ] raise: AssertionFailure.
	self assert: 'boom' equals: ([ 3 assert: false description: 'boom' ] on: AssertionFailure do: [ :e | e messageText ]).
	self assert: 'lazy' equals: ([ 3 assert: false description: [ 'lazy' ] ] on: AssertionFailure do: [ :e | e messageText ]).
	[ true ] assert.
	self should: [ [ false ] assert ] raise: AssertionFailure
]

{ #category : #tests }
ObjectProtocolTest >> testBlockArgumentCountAndCharacters [
	self assert: 0 equals: [ 1 ] argumentCount.
	self assert: 2 equals: [ :a :b | a ] argumentCount.
	self assert: $a isAlphaNumeric.
	self assert: $5 isAlphaNumeric.
	self deny: $_ isAlphaNumeric.
	self deny: $  isAlphaNumeric
]

{ #category : #tests }
ObjectProtocolTest >> testClassMetadata [
	"§28.4: class metadata, region 0's, which every caller may read."
	self assert: #(#array #firstIndex #lastIndex) equals: OrderedCollection instVarNames asArray.
	self assert: OrderedCollection instVarNames asArray equals: OrderedCollection allInstVarNames asArray.
	self assert: #(#messageText #signalContext #cause) equals: Exception allInstVarNames asArray.
	self assert: 3 equals: Exception instSize.
	self assert: 2 equals: Association instSize.
	self assert: Object equals: OrderedCollection allSuperclasses last.
	self assert: (OrderedCollection allSuperclasses includes: Collection).
	self deny: (OrderedCollection allSuperclasses includes: OrderedCollection).
	self assert: (Set allSelectors includes: #add:).
	self assert: (Set allSelectors includes: #printString).
	self assert: Collection equals: (OrderedCollection whichClassIncludesSelector: #isEmptyOrNil).
	self assert: nil equals: (OrderedCollection whichClassIncludesSelector: #nonesuchSelector).
	self assert: ((Object sourceCodeAt: #isNil) includesSubstring: 'isNil').
	self assert: (Exception classVarNames includes: #Tags).
	self assert: Exception classVarNames equals: Exception class classVarNames.
	self assert: Object equals: Object class theNonMetaClass.
	self assert: Object equals: Object theNonMetaClass
]
