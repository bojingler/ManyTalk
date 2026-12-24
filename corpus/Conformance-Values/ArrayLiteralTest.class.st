"Conformance tests for array literals (spec §1.11; ADR-042) and for the core values and identity
objects they are told apart from: rows F-34.3-371 to F-34.3-376. A literal is a completed value of
the class LiteralArray; a brace expression and a string builder are identity objects."
Class {
	#name : #ArrayLiteralTest,
	#superclass : #TestCase,
	#category : 'Conformance-Values'
}

{ #category : #fixture }
ArrayLiteralTest >> pairs [
	"The literal of ConformanceLiteralActor class >> pairs, written a second time."
	^ #((1 one) (2 'two' $2) #[3 4] nil true)
]

{ #category : #fixture }
ArrayLiteralTest >> actor [
	^ (Actor spawn: ConformanceLiteralActor with: (ActorSpec named: 'literals')) reference
]

{ #category : #fixture }
ArrayLiteralTest >> deny: anObject equalsEitherWay: another [
	"The two are neither = nor ==, whichever is asked."
	self deny: anObject = another.
	self deny: another = anObject.
	self deny: anObject == another.
	self deny: another == anObject
]

{ #category : #tests }
ArrayLiteralTest >> testLiteralsWithEqualElementsAreOneValue [
	"§1.11: wherever each is written, however often each is evaluated, by whichever compiler; = by =
	of the elements, == by ==; and no store changes one."
	<conforms: 'F-34.3-371'>
	| again compiled literal |
	again := (1 to: 2) collect: [ :i | self pairs ].
	compiled := Compiler evaluate: '#((1 one) (2 ''two'' $2) #[3 4] nil true)'.
	{ again at: 1. again at: 2. compiled. ConformanceLiteralActor pairs } do: [ :each |
		self assert: each == self pairs.
		self assert: each = self pairs.
		self assert: self pairs == each.
		self assert: each hash equals: self pairs hash.
		self assert: each identityHash equals: self pairs hash ].
	self assert: #() == #().
	self assert: #() hash equals: #() hash.
	self assert: #(x y) == #(#x #y).
	self assert: #(x (y)) == #(#x #(#y)).
	self deny: #(1 2) = #(2 1).
	self deny: #(1 2) = #(1 2 3).
	self deny: #(1 (2)) = #(1 2).
	self assert: #(1) = #(1.0).
	self deny: #(1) == #(1.0).
	literal := #(1 2).
	self should: [ literal at: 1 put: 9 ] raise: ImmutableError.
	self assert: 1 equals: (literal at: 1).
	self assert: literal == #(1 2)
]

{ #category : #tests }
ArrayLiteralTest >> testEqualityAndIdentityOfLiteralsFollowTheirElements [
	"§1.11, §1.8.4: = by = of the elements, == by ==, at every depth."
	self assert: #(1) = #(1.0).
	self assert: #(1.0) = #(1).
	self assert: #(1) hash equals: #(1.0) hash.
	self deny: #(1) == #(1.0).
	self assert: #(a (1 0.5)) = #(a (1.0 0.5)).
	self deny: #(a (1 0.5)) == #(a (1.0 0.5)).
	self deny: #(#a) = #('a').
	self deny: #($a) = 'a'.
	self deny: 'a' = #($a).
	self deny: #() = ''.
	self deny: #(1 2) = #[1 2].
	self deny: #[1 2] = #(1 2)
]

{ #category : #tests }
ArrayLiteralTest >> testAStoreIntoALiteralIsRejectedWithoutEffect [
	"§1.2, §1.11: no program stores into a literal, by its protocol or by reflection."
	| literal |
	literal := #(1 (2 3)).
	{ [ literal at: 1 put: 9 ]. [ literal basicAt: 1 put: 9 ]. [ (literal at: 2) at: 1 put: 9 ] } do: [ :each |
		self should: each raise: ImmutableError ].
	self should: [ literal basicResize: 1 ] raise: Error.
	self assert: literal == #(1 (2 3)).
	self assert: literal copy == literal.
	self assert: literal deepCopy == literal
]

{ #category : #tests }
ArrayLiteralTest >> testALiteralEqualsNoMutableArray [
	"§1.1, §1.11: a value and an identity object are never equal, in either direction."
	| members |
	self deny: #(1 2) equalsEitherWay: { 1. 2 }.
	self deny: #() equalsEitherWay: (Array new: 0).
	self deny: #(1 2) equalsEitherWay: #(1 2) asArray.
	self deny: #(1 2) equalsEitherWay: { 1. 2 } asReadOnlyCopy.
	self deny: #(1 2) equalsEitherWay: (OrderedCollection with: 1 with: 2).
	self deny: #(1 2) equalsEitherWay: (1 to: 2).
	self deny: { #(1) } equalsEitherWay: #(#(1)).
	self deny: #(1 2) class == Array.
	self deny: (#(1 2) isKindOf: Array).
	self assert: #(1 2) isArray.
	members := Set new.
	members add: #(1 2); add: { 1. 2 }; add: #(1 2).
	self assert: 2 equals: members size
]

{ #category : #tests }
ArrayLiteralTest >> testAResultCollectionEqualsNoLiteral [
	"§1.11, §11.4: a literal equals no mutable Array, and what a collection operation answers is
	one: its elements are compared one by one, or one side is converted."
	<conforms: 'F-34.3-372'>
	| squares |
	self deny: #(1 4 9) equalsEitherWay: { 1. 4. 9 }.
	squares := #(1 2 3) parallelCollect: [ :each | each * each ].
	self deny: squares equalsEitherWay: #(1 4 9).
	squares with: #(1 4 9) do: [ :found :wanted | self assert: found = wanted ].
	self assert: 3 equals: squares size.
	self assert: squares = #(1 4 9) asArray.
	self assert: squares asLiteralArray == #(1 4 9).
	{ #(1 2 3) collect: [ :each | each ]. #(3 1 2) sorted. #(1 2) , #(3). #(0 1 2 3) copyFrom: 2 to: 4 } do: [ :each |
		self deny: each equalsEitherWay: #(1 2 3).
		self assert: each = { 1. 2. 3 }.
		each at: 1 put: 0 ].
	self assert: #(1 2 3) == #(1 2 3)
]

{ #category : #tests }
ArrayLiteralTest >> testALiteralCrossesEveryBoundaryAsItself [
	"§1.11, §7: admissible for repeated sharing; it arrives == to the literal, in a process, a
	structured child, a shared cell and an actor's turn, and comes back so. The corpus offers no
	instance enumeration, so none yields a literal."
	<conforms: 'F-34.3-373'>
	| literal shared actor |
	literal := self pairs.
	self assert: (literal boundaryAssessmentFor: #shared mode: #repeatedSharing) == #admissible.
	self assert: [ literal == #((1 one) (2 'two' $2) #[3 4] nil true) ] future value.
	self assert: [ literal ] future value == literal.
	(#(1 2 3) parallelCollect: [ :each | literal ]) do: [ :each | self assert: each == self pairs ].
	shared := SharedStorage size: 1 initial: nil.
	shared at: 1 put: literal.
	self assert: [ shared at: 1 ] future value == literal.
	actor := self actor.
	self assert: (actor request: #isPairs: with: literal) value.
	self assert: (actor request: #answer: with: literal) value == literal.
	self assert: (Transaction atomic: [ literal ]) == literal.
	#(#allInstances #allInstancesDo: #allSubInstances #someInstance) do: [ :each |
		self deny: (LiteralArray respondsTo: each) ]
]

{ #category : #tests }
ArrayLiteralTest >> testABraceExpressionMakesANewArrayEachTime [
	"§1.11, §4.12.2: a brace expression is no literal; the two evaluations share nothing, and each
	Array belongs to the domain selected where the expression is evaluated."
	<conforms: 'F-34.3-374'>
	| var inside made first second region |
	made := (1 to: 2) collect: [ :i | { 1. 2 } ].
	first := made at: 1.
	second := made at: 2.
	self deny: first == second.
	self assert: first = second.
	self assert: Array == first class.
	first at: 1 put: 9.
	self assert: { 9. 2 } equals: first.
	self assert: { 1. 2 } equals: second.
	region := OwnedRegion create.
	region allocateDuring: [ inside := { 1. 2 } ].
	self shouldnt: [ region registerRangeOf: inside from: 1 length: 2 ] raise: InvalidFootprint.
	self should: [ region registerRangeOf: second from: 1 length: 2 ] raise: Error
]

{ #category : #tests }
ArrayLiteralTest >> testASealedRegionRefusesArraysAndNoLiteral [
	"§1.11, §4.12.2: a sealed region refuses the Array of a brace expression and that of asArray; a
	literal belongs to no region, so its evaluation, its conversion to a literal and the operations
	that only read one are not refused."
	| region refused names literal var unit |
	refused := Array new: 2.
	names := Array new: 3.
	region := OwnedRegion create.
	self should: [ region registerRangeOf: #(1 2) from: 1 length: 2 ] raise: Error.
	literal := #(first) copyFrom: 1 to: 1.
	region allocateDuring: [
		unit := TransferUnit define: region.
		refused at: 1 put: ([ { 1. 2 }. #made ] on: RegionSealed do: [ :e | e return: #refused ]).
		refused at: 2 put: ([ #(1 2) asArray. #made ] on: RegionSealed do: [ :e | e return: #refused ]).
		names at: 1 put: #(1 2).
		names at: 2 put: (CapturePlan snapshotting: #(first)) snapshotting.
		names at: 3 put: (3 perform: #between:and: withArguments: #(1 4)).
		unit unseal ].
	self assert: #(refused refused) asArray equals: refused.
	self assert: { #(1 2). #(first). true } equals: names.
	self assert: literal asLiteralArray == #(first)
]

{ #category : #tests }
ArrayLiteralTest >> testAConversionAnswersTheLiteralWithTheSameElements [
	"§1.11: a corpus conversion answers a further member of the domain, == to the literal; it is
	shallow and refuses what no literal holds, an instance of an application's subclass of a core
	value class included, which is no member of its superclass's domain (§1.7.2)."
	self assert: { 1. #a. 'b'. $c. #[1]. nil. true. 1 / 3. 2 raisedTo: 80. #(d) } asLiteralArray hash
		equals: { 1. #a. 'b'. $c. #[1]. nil. true. 1 / 3. 2 raisedTo: 80. #(d) } asLiteralArray hash.
	self assert: { 1. #a. 'b'. $c. #[1]. nil. #(d) } asLiteralArray == #(1 a 'b' $c #[1] nil (d)).
	self assert: (OrderedCollection with: 1 with: 2) asLiteralArray == #(1 2).
	self assert: (1 to: 3) asLiteralArray == #(1 2 3).
	self assert: 'ab' asLiteralArray == #($a $b).
	self assert: (ConformanceAmount amount: 3) isNumber.
	{ { { 1 } }. { IdentityObject new }. { ConformancePoint x: 1 y: 2 }. { 1 to: 2 }. { Array }.
		{ ConformanceAmount amount: 3 } } do: [ :each |
		self should: [ each asLiteralArray ] raise: ValueConstructionError ].
	self should: [ LiteralArray new ] raise: Error
]

{ #category : #tests }
ArrayLiteralTest >> testTheCoreDomainsStayDistinct [
	"§1.8: a symbol, a string, a character, a number and a boolean with the same text or code."
	<conforms: 'F-34.3-375'>
	| members |
	self deny: #abc equalsEitherWay: 'abc'.
	self deny: $a equalsEitherWay: 'a'.
	self deny: $a equalsEitherWay: 97.
	self deny: nil equalsEitherWay: false.
	members := Set new.
	members add: #abc; add: 'abc'; add: #abc.
	self assert: 2 equals: members size.
	self assert: ((members includes: #abc) and: [ members includes: 'abc' ])
]

{ #category : #tests }
ArrayLiteralTest >> testAStringBuilderIsAnIdentityObject [
	"§1.3: a builder is compared by identity; what it completes is a value of its own."
	<conforms: 'F-34.3-376'>
	| builder other first second |
	builder := StringBuilder new.
	other := StringBuilder new.
	builder nextPutAll: 'abc'.
	other nextPutAll: 'abc'.
	self deny: builder == other.
	self deny: builder isValue.
	first := builder contents.
	second := builder contents.
	self assert: first == second.
	self assert: first == other contents.
	builder nextPutAll: 'def'.
	self assert: 'abc' equals: first.
	self assert: first == second.
	self assert: 'abcdef' equals: builder contents
]
