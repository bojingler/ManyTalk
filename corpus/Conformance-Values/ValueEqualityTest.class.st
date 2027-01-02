"Conformance tests for the value block of spec §34.3 (rows F-34.3-047 to F-34.3-054, with
F-34.3-189, F-34.3-190, F-34.3-200 and F-34.3-201 from the specification's revisions of
2026-10-19): nominal domains, derived hashing, identity-bearing values, replaceable behaviour
versus the protected semantic core, descriptor immutability, completion validation, the
baseline numeric domain (§1.8.4) — whose equal values of different classes stay
distinguishable and whose order is total and exact, with scaled decimals since the revision of
2026-12-08 (F-34.3-231 to F-34.3-233; the administrator's decision D175) —, representation
identity (§1.1-1.2) and values whose components are shared (§1.4; F-34.3-358, F-34.3-359,
F-34.3-367): compared, hashed and handed over at the cost of what is stored. A test that shows a
row names it with a <conforms: 'ID'> pragma. The three tests of inherited fields (§1.7.1, §1.9.2)
show none: ConformanceQuantity and the classes under it, built from their files, have the keys and
the constraints that their headers and their superclasses' headers declare."
Class {
	#name : #ValueEqualityTest,
	#superclass : #TestCase,
	#category : 'Conformance-Values'
}

{ #category : #tests }
ValueEqualityTest >> testIdenticalFieldsUnequal [
	<conforms: 'F-34.3-047'>
	| point twin first second |
	point := ConformancePoint x: 1 y: 2.
	twin := ConformanceTwin x: 1 y: 2.
	self deny: point = twin.
	self deny: twin = point.
	self deny: point == twin.
	self assert: point = (ConformancePoint x: 1 y: 2).
	"Two runtime declarations with the same name and fields are still two domains (§1.7.2)."
	first := ValueClass named: #ConformanceDeclared fields: #(x y) equalityKey: #(x y).
	second := ValueClass named: #ConformanceDeclared fields: #(x y) equalityKey: #(x y).
	self deny: first == second.
	self deny: first valueDescriptor domain == second valueDescriptor domain.
	self deny: (first fromFields: #(1 2)) = (second fromFields: #(1 2)).
	self assert: (first fromFields: #(1 2)) = (first fromFields: #(1 2))
]

{ #category : #tests }
ValueEqualityTest >> testEqualValuesEqualHashes [
	<conforms: 'F-34.3-048'>
	| a b loud |
	a := ConformancePoint x: 3 y: 4.
	b := ConformancePoint x: 3 y: 4.
	self assert: a = b.
	self assert: a hash = b hash.
	self assert: a identityHash = a hash.
	self assert: a == b.
	"Only the key field counts; the note differs."
	self assert: (ConformanceRecord key: 1 note: 'a') = (ConformanceRecord key: 1 note: 'b').
	self assert: (ConformanceRecord key: 1 note: 'a') hash = (ConformanceRecord key: 1 note: 'b') hash.
	"Equality and hashing of a value embedding an identity object never send its = or hash."
	loud := ConformanceLoudIdentity new.
	self shouldnt: [ (ConformanceBox around: loud) = (ConformanceBox around: loud) ] raise: Error.
	self assert: (ConformanceBox around: loud) = (ConformanceBox around: loud).
	self shouldnt: [ (ConformanceBox around: loud) hash ] raise: Error.
	self assert: (ConformanceBox around: loud) hash = (ConformanceBox around: loud) hash
]

{ #category : #tests }
ValueEqualityTest >> testTheDefaultKeyHasTheInheritedFields [
	"§1.7.1: the default equality key contains every representation field in declaration order. A
	class that declares no field has its superclass's in its key, and one that declares some has the
	inherited ones before them."
	| metres feet set dictionary |
	self assert: ConformanceQuantity valueDescriptor isNil.
	self assert: ConformanceBareQuantity valueDescriptor fieldNames asArray equals: #(#unit) asArray.
	self assert: ConformanceBareQuantity valueDescriptor equalityKeyNames asArray equals: #(#unit) asArray.
	self assert: ConformanceCount valueDescriptor fieldNames asArray equals: #(#unit #count) asArray.
	self assert: ConformanceCount valueDescriptor equalityKeyNames asArray equals: #(#unit #count) asArray.
	self deny: (ConformanceBareQuantity unit: #metre) = (ConformanceBareQuantity unit: #foot).
	self deny: (ConformanceBareQuantity unit: #metre) hash = (ConformanceBareQuantity unit: #foot) hash.
	self assert: (ConformanceBareQuantity unit: #metre) = (ConformanceBareQuantity unit: #metre).
	metres := ConformanceCount unit: #metre count: 3.
	feet := ConformanceCount unit: #foot count: 3.
	self deny: metres = feet.
	self assert: metres ~= feet.
	self deny: metres == feet.
	self deny: metres hash = feet hash.
	self deny: metres = (ConformanceCount unit: #metre count: 4).
	self assert: metres = (ConformanceCount unit: #metre count: 3).
	self assert: metres == (ConformanceCount unit: #metre count: 3).
	self assert: metres hash = (ConformanceCount unit: #metre count: 3) hash.
	set := Set new.
	set add: metres; add: feet; add: (ConformanceCount unit: #metre count: 3).
	self assert: set size equals: 2.
	self assert: (set includes: (ConformanceCount unit: #foot count: 3)).
	self deny: (set includes: (ConformanceCount unit: #yard count: 3)).
	dictionary := Dictionary new.
	dictionary at: metres put: 'metres'.
	dictionary at: feet put: 'feet'.
	self assert: dictionary size equals: 2.
	self assert: (dictionary at: (ConformanceCount unit: #metre count: 3)) equals: 'metres'.
	self assert: (dictionary at: (ConformanceCount unit: #foot count: 3)) equals: 'feet'.
	"A subclass has a domain of its own (§1.7.2), whatever fields the two share."
	self deny: ConformanceBareQuantity valueDescriptor domain == ConformanceCount valueDescriptor domain
]

{ #category : #tests }
ValueEqualityTest >> testAKeyNamesInheritedFieldsAndLeavesOneOut [
	"§1.7.1: an explicit key selects among all representation fields, the inherited ones too, in its
	own order; values that differ in a field left out are equal, and not the same representation
	(§1.1)."
	| metres feet |
	self assert: ConformanceNotedCount valueDescriptor fieldNames asArray equals: #(#unit #count #note) asArray.
	self assert: ConformanceNotedCount valueDescriptor equalityKeyNames asArray equals: #(#note #count) asArray.
	self assert: ConformanceNotedCount valueDescriptor equalityKey asArray equals: #(2 1) asArray.
	metres := ConformanceNotedCount unit: #metre count: 3 note: 'a'.
	feet := ConformanceNotedCount unit: #foot count: 3 note: 'a'.
	self assert: metres = feet.
	self assert: metres hash = feet hash.
	self deny: metres == feet.
	self assert: metres unit equals: #metre.
	self assert: feet unit equals: #foot.
	self assert: (Set new add: metres; add: feet; yourself) size equals: 1.
	self deny: metres = (ConformanceNotedCount unit: #metre count: 4 note: 'a').
	self deny: metres = (ConformanceNotedCount unit: #metre count: 3 note: 'b')
]

{ #category : #tests }
ValueEqualityTest >> testAnInheritedFieldKeepsItsConstraint [
	"§1.9.1, §1.9.2: ConformanceCount constrains count to a number, and count is a number in
	ConformanceNotedCount too, whose header does not repeat it; unit, a field of the abstract
	ConformanceQuantity, is a value in all three classes under it."
	self assert: ConformanceBareQuantity valueDescriptor constraints asArray equals: { #value }.
	self assert: ConformanceCount valueDescriptor constraints asArray equals: { #value. #number }.
	self assert: ConformanceNotedCount valueDescriptor constraints asArray equals: { #value. #number. nil }.
	self should: [ ConformanceBareQuantity unit: OrderedCollection new ] raise: ValueConstructionError.
	self should: [ ConformanceCount unit: OrderedCollection new count: 3 ] raise: ValueConstructionError.
	self should: [ ConformanceCount unit: #metre count: 'three' ] raise: ValueConstructionError.
	self should: [ ConformanceNotedCount unit: #metre count: 'three' note: 'a' ] raise: ValueConstructionError.
	self should: [ ConformanceNotedCount fromFields: { #metre. 'three'. 'a' } ] raise: ValueConstructionError.
	self assert: (ConformanceNotedCount fromFields: { 1. 3. 2 }) count equals: 3.
	"The image has the constraints of an abstract class, which has no descriptor."
	self assert: ConformanceQuantity valueDescriptor isNil.
	self assert: (Behavior fieldConstraintsOf: ConformanceQuantity) asArray equals: { #value }.
	self assert: (Behavior fieldConstraintsOf: ConformanceCount) == ConformanceCount valueDescriptor constraints.
	self assert: (Behavior fieldConstraintsOf: ValueObject) isNil.
	self assert: (Behavior fieldConstraintsOf: ZeroDivide) isNil.
	self should: [ (Behavior fieldConstraintsOf: ConformanceQuantity) at: 1 put: nil ] raise: ImmutableError.
	self should: [ Behavior fieldConstraintsOf: ConformanceQuantity class ] raise: InvalidArgument
]

{ #category : #tests }
ValueEqualityTest >> testMutableContentsDoNotChangeEnclosingValue [
	<conforms: 'F-34.3-049'>
	| cell box hashBefore otherCell |
	cell := OrderedCollection new.
	box := ConformanceBox around: cell.
	hashBefore := box hash.
	cell add: 1; add: 2.
	self assert: box hash = hashBefore.
	self assert: box = (ConformanceBox around: cell).
	self assert: box hash = (ConformanceBox around: cell) hash.
	"An equal but distinct identity object is a different key component (§1.4)."
	otherCell := OrderedCollection new.
	otherCell add: 1; add: 2.
	self assert: cell = otherCell.
	self deny: box = (ConformanceBox around: otherCell)
]

{ #category : #tests }
ValueEqualityTest >> testReplacementLeavesSemanticKeysUnchanged [
	<conforms: 'F-34.3-050'>
	| record same accessor factory printer hashBefore |
	record := ConformanceRecord key: 7 note: 'original'.
	same := ConformanceRecord key: 7 note: 'other'.
	hashBefore := record hash.
	accessor := ConformanceRecord >> #key.
	factory := ConformanceRecord class >> #key:note:.
	printer := ConformanceRecord >> #printOn:.
	[
		ConformanceRecord addSelector: #key withMethod: (ConformanceRecord >> #misreportedKey).
		ConformanceRecord class addSelector: #key:note: withMethod: (ConformanceRecord class >> #alternativeKey:note:).
		ConformanceRecord addSelector: #printOn: withMethod: (ConformanceRecord >> #alternativePrintOn:).
		self assert: record key = 1007.
		self assert: (record printString beginsWith: 'REC<').
		self assert: record = same.
		self assert: record hash = hashBefore.
		self assert: record = (ConformanceRecord key: 7 note: 'made by the new factory').
		self deny: record = (ConformanceRecord key: 8 note: 'original') ]
			ensure: [
				ConformanceRecord addSelector: #key withMethod: accessor.
				ConformanceRecord class addSelector: #key:note: withMethod: factory.
				ConformanceRecord addSelector: #printOn: withMethod: printer ].
	self assert: record key = 7
]

{ #category : #tests }
ValueEqualityTest >> testProtectedEqualityNotReplaceable [
	<conforms: 'F-34.3-051'>
	self should: [ ConformanceRecord addSelector: #= withMethod: (ConformanceRecord >> #bogusEquals:) ] raise: ProtectedSemanticsError.
	self should: [ ConformanceRecord addSelector: #== withMethod: (ConformanceRecord >> #bogusEquals:) ] raise: ProtectedSemanticsError.
	self should: [ ConformanceRecord addSelector: #hash withMethod: (ConformanceRecord >> #bogusHash) ] raise: ProtectedSemanticsError.
	self should: [ ConformanceRecord addSelector: #identityHash withMethod: (ConformanceRecord >> #bogusHash) ] raise: ProtectedSemanticsError.
	self deny: (ConformanceRecord includesSelector: #=).
	self deny: (ConformanceRecord key: 1 note: '') = (ConformanceRecord key: 2 note: '').
	self deny: (ConformanceRecord key: 1 note: '') hash = 42
]

{ #category : #tests }
ValueEqualityTest >> testDescriptorChangesRejected [
	<conforms: 'F-34.3-052'>
	| existing hashBefore descriptor replacement |
	existing := ConformancePoint x: 1 y: 2.
	hashBefore := existing hash.
	descriptor := ConformancePoint valueDescriptor.
	"Completed values and descriptors are immutable through every reflective path (§1.10)."
	self should: [ existing instVarAt: 1 put: 99 ] raise: ImmutableError.
	self should: [ descriptor instVarAt: 2 put: #(x y z) ] raise: ProtectedObjectError.
	self should: [ descriptor equalityKey at: 1 put: #y ] raise: ImmutableError.
	"A new declaration under the same name is a new class; the existing class and its values
	are untouched and the global binding is not rebound implicitly (§1.10, §28.6)."
	replacement := ValueClass named: #ConformancePoint fields: #(x y z) equalityKey: #(x y z).
	self deny: replacement == ConformancePoint.
	self assert: (Smalltalk at: #ConformancePoint) == ConformancePoint.
	self assert: existing class == ConformancePoint.
	self assert: ConformancePoint valueDescriptor fieldNames = #(x y) asArray.
	self assert: existing hash = hashBefore.
	self assert: existing = (ConformancePoint x: 1 y: 2).
	self deny: existing = (replacement fromFields: #(1 2 nil))
]

{ #category : #tests }
ValueEqualityTest >> testConstructionRejections [
	<conforms: 'F-34.3-053'>
	| unfinished constraints |
	unfinished := ConformanceLink unfinishedTo: nil.
	self deny: unfinished isCompleted.
	self should: [ ConformanceLink to: unfinished ] raise: ValueConstructionError.
	self should: [ ConformanceLink selfReferential complete ] raise: ValueConstructionError.
	self should: [ ConformanceLink to: OrderedCollection new ] raise: ValueConstructionError.
	self should: [ Interval from: 'a' to: 3 ] raise: ValueConstructionError.
	self assert: (ConformanceLink to: (ConformanceLink to: nil)) isCompleted.
	constraints := Dictionary new.
	constraints at: #a put: #unicorn.
	self should: [ ValueClass named: #ConformanceBad fields: #(a) equalityKey: #(a) constraints: constraints ] raise: InvalidDeclaration.
	self should: [ ValueClass named: #ConformanceBad fields: #(a a) equalityKey: #(a) ] raise: InvalidDeclaration.
	self should: [ ValueClass named: #ConformanceBad fields: #(a) equalityKey: #(b) ] raise: InvalidDeclaration
]

{ #category : #tests }
ValueEqualityTest >> testCompletionChecksFieldsOutsideTheKey [
	<conforms: 'F-34.3-358'>
	"§1.3: every representation field of a completed value holds a completed value or an identity
	reference, whether or not it belongs to the key. ConformanceRecord's note does not. The refused
	storage stays what it was, unfinished, and completes once its note is a value."
	| unfinished record |
	unfinished := ConformanceLink unfinishedTo: nil.
	self should: [ ConformanceRecord key: 1 note: unfinished ] raise: ValueConstructionError.
	record := ConformanceRecord basicNew.
	{ unfinished. record } do: [ :construction |
		record setKey: 1 note: construction.
		self should: [ record complete ] raise: ValueConstructionError.
		self deny: record isCompleted.
		self deny: record = (ConformanceRecord key: 1 note: 'x').
		self should: [ ConformanceLink to: record ] raise: ValueConstructionError ].
	self deny: unfinished isCompleted.
	record setKey: 1 note: 'x'.
	self assert: record complete == (ConformanceRecord key: 1 note: 'x')
]

{ #category : #tests }
ValueEqualityTest >> testSixtyFourSharedLevelsCompareAndHash [
	<conforms: 'F-34.3-359'>
	"§1.4: two values of sixty-four levels, each pairing the level below with itself, built one after
	the other. Followed by path, a comparison would look at 2^64 leaves."
	| levels first second other |
	levels := [ :leaf | (1 to: 64) inject: leaf into: [ :below :each | ConformancePoint x: below y: below ] ].
	first := levels value: 'leaf'.
	second := levels value: 'leaf' reversed reversed.
	other := levels value: 'other'.
	self assert: first = second.
	self assert: first == second.
	self deny: first ~= second.
	self deny: first ~~ second.
	self assert: first hash = second hash.
	self assert: first identityHash = second identityHash.
	self deny: first = other.
	self deny: first == other
]

{ #category : #tests }
ValueEqualityTest >> testFortySharedLevelsAreHeld [
	<conforms: 'F-34.3-367'>
	"§1.4: forty completions, not the 2^40 pairs that the paths would count. The levels are all held
	while more are built, and the last one still leads down to its leaf."
	| levels var value |
	levels := OrderedCollection with: 'leaf'.
	40 timesRepeat: [ levels add: (ConformancePoint x: levels last y: levels last) ].
	100 timesRepeat: [ self assert: ((1 to: 40) inject: 'leaf' into: [ :below :each | ConformancePoint x: below y: below ]) == levels last ].
	value := levels last.
	40 to: 1 by: -1 do: [ :index |
		self assert: value == (levels at: index + 1).
		value := index even ifTrue: [ value x ] ifFalse: [ value y ] ].
	self assert: 'leaf' equals: value
]

{ #category : #tests }
ValueEqualityTest >> testNumericRepresentationsAgree [
	<conforms: 'F-34.3-054'>
	<conforms: 'F-34.3-190'>
	| representations large nan |
	large := 2 raisedTo: 64.
	self assert: large class == LargeInteger.
	self assert: (1 / 2) class == Fraction.
	representations := Array with: 4 with: 4.0 with: 1 / 2 with: 0.5 with: large with: large asFloat.
	representations do: [ :a |
		representations do: [ :b |
			self assert: (a = b) = (b = a).
			(a = b)
				ifTrue: [ self assert: a hash = b hash. self deny: a < b. self deny: b < a ]
				ifFalse: [ self assert: (a < b or: [ b < a ]) ].
			representations do: [ :c | (a = b and: [ b = c ]) ifTrue: [ self assert: a = c ] ] ] ].
	self assert: 4 = 4.0.
	self assert: (1 / 2) = 0.5.
	self assert: large = large asFloat.
	self deny: (1 / 3) = (1 / 3) asFloat.
	self deny: 0.1 = (1 / 10).
	self assert: 0.0 = -0.0.
	self assert: 0.0 hash = -0.0 hash.
	nan := Float nan.
	self assert: nan = nan.
	self deny: (nan ieeeEquals: nan).
	self assert: (0.0 ieeeEquals: -0.0)
]

{ #category : #tests }
ValueEqualityTest >> testEqualValuesOfOtherClassesAreNotSubstitutable [
	<conforms: 'F-34.3-189'>
	| one pairs |
	"§34.3 'cross-class value equality (1 = 1/1) with class-sensitive and reflective operations
	(non-substitution)' (§1.1: value equality does not imply equal classes or interchangeable
	reflective representations; §1.5: the specification's (1/1) is realized as Fraction
	numerator: 1 denominator: 1, while Integer >> / answers 1; §1.8.4). Each pair is equal and
	equally hashed, and its class, its class tests, its printed form and == still tell the two
	apart."
	one := Fraction numerator: 1 denominator: 1.
	self assert: (1 / 1) class == SmallInteger.
	self assert: one class == Fraction.
	self assert: 1 isInteger.
	self deny: one isInteger.
	self assert: '(1/1)' equals: one printString.
	pairs := Array
		with: 1 -> one
		with: 4 -> 4.0
		with: (1 / 2) -> 0.5
		with: (2 raisedTo: 64) -> (2 raisedTo: 64) asFloat.
	pairs do: [ :pair |
		self assert: pair key = pair value.
		self assert: pair value = pair key.
		self assert: pair key hash = pair value hash.
		self deny: pair key class == pair value class.
		self deny: pair key == pair value.
		self deny: pair key printString = pair value printString ].
	self assert: (4 isKindOf: Integer).
	self deny: (4.0 isKindOf: Integer).
	self assert: ((1 / 2) isKindOf: Fraction).
	self deny: (0.5 isKindOf: Fraction)
]

{ #category : #tests }
ValueEqualityTest >> testRepresentationIdentityOfValues [
	<conforms: 'F-34.3-200'>
	| point keyed first second cell |
	"§34.3 'representation identity of values: 1 == 1.0 and 0.0 == -0.0 false, separately
	constructed values with identical representations ==, and a value == to its transferred or
	reconstructed copy' (§1.1-1.2, §1.7.1, §1.8.4): for values, == compares class and
	representation, never allocation. Values equal by a key that leaves a field out are not ==
	when that field differs."
	self deny: 1 == 1.0.
	self deny: 0.0 == -0.0.
	self deny: 1 == (Fraction numerator: 1 denominator: 1).
	self assert: 1 == 1.
	self assert: (2 raisedTo: 100) == (2 raisedTo: 100).
	self assert: (1 / 2) == (1 / 2).
	self assert: Float nan == (0.0 / 0.0).
	self assert: 'text' , 'ual' == 'textual'.
	point := ConformancePoint x: 1 y: 2.
	self assert: point == (ConformancePoint x: 1 y: 2).
	self deny: point == (ConformancePoint x: 1 y: 3).
	keyed := ValueClass named: #ConformanceKeyed fields: #(key note) equalityKey: #(key).
	first := keyed fromFields: #(1 #a).
	second := keyed fromFields: #(1 #b).
	self assert: first = second.
	self assert: first hash = second hash.
	self deny: first == second.
	self assert: first == (keyed fromFields: #(1 #a)).
	self assert: point == [ point ] future value.
	self assert: point == [ ConformancePoint x: 1 y: 2 ] future value.
	cell := SharedStorage size: 1 initial: nil.
	cell at: 1 put: point.
	self assert: point == (cell at: 1)
]

{ #category : #tests }
ValueEqualityTest >> testTheNumericOrderIsTotalAndExact [
	<conforms: 'F-34.3-201'>
	| huge numbers |
	"§34.3 'the total numeric order: exact comparison of fractions and floating-point values,
	infinities against integers beyond the floating-point range, NaN above every number, and
	max: and min: consistent with it' (§1.8.4). For every pair exactly one of <, = and > holds,
	and <= is the negation of the reversed <."
	huge := 2 raisedTo: 2000.
	self assert: (1 / 3) > 0.3333333333333333.
	self assert: 0.3333333333333333 < (1 / 3).
	self assert: 0.1 > (1 / 10).
	self assert: Float infinity > huge.
	self assert: huge < Float infinity.
	self assert: Float infinity negated < huge negated.
	self assert: Float nan > Float infinity.
	self assert: 1 < Float nan.
	self assert: Float nan <= Float nan.
	self deny: Float nan < Float nan.
	self deny: -0.0 < 0.0.
	self assert: -0.0 <= 0.
	self assert: (Float nan max: 1) isNaN.
	self assert: 1 equals: (Float nan min: 1).
	self assert: (1 / 3) equals: ((1 / 3) max: 0.3333333333333333).
	numbers := { 0. 1. -1. 1 / 3. 0.3333333333333333. 0.0. -0.0. Float nan. Float infinity.
		Float infinity negated. huge. huge negated. Fraction numerator: 1 denominator: 1 }.
	numbers do: [ :a |
		numbers do: [ :b | | holding |
			holding := (Array with: a < b with: a = b with: b < a) select: [ :each | each ].
			self assert: 1 equals: holding size.
			self assert: (a <= b) equals: (b < a) not.
			self assert: (a max: b) = (b max: a).
			self assert: (a min: b) = (b min: a) ] ]
]

{ #category : #tests }
ValueEqualityTest >> testScaledDecimalsEqualTheirExactValue [
	<conforms: 'F-34.3-231'>
	"§34.3 'scaled decimals equal to the integers, fractions, and floating-point values of the
	same exact value whatever their scale ..., while 1.5s1 == (3/2) is false and 1.5s1
	printString is '1.5s1'' (§1.8.4, D175): the scale is no part of the value; class, ==
	and printing still tell the representations apart."
	self assert: 0s2 = 0.
	self assert: 1.5s1 = (3 / 2).
	self assert: 1.5s1 = 1.5.
	self assert: 1.5s1 = 1.50s2.
	self assert: (3 / 2) = 1.5s1.
	self assert: 1.5 = 1.5s1.
	self deny: 1.5s1 = 1.6s1.
	self deny: 0.1s1 = 0.1.
	self deny: 1.5s1 == (3 / 2).
	self deny: 1.5s1 == 1.50s2.
	self assert: 1.5s1 == 1.5s1.
	self assert: ScaledDecimal equals: 1.5s1 class.
	self assert: '1.5s1' equals: 1.5s1 printString.
	self assert: '1.50s2' equals: 1.50s2 printString
]

{ #category : #tests }
ValueEqualityTest >> testEqualNumbersOfAllFourKindsHashAlike [
	<conforms: 'F-34.3-232'>
	"§34.3 'equal numbers of all four kinds hashing alike, so that a hashed collection given 0,
	0s2, and 0.0 holds one member' (§1.8.4, D175)."
	| zeros groups set |
	zeros := Set new.
	zeros add: 0; add: 0s2; add: 0.0.
	self assert: 1 equals: zeros size.
	groups := { { 0. 0s2. 0.0. -0.0. 0s0 }. { 3 / 2. 1.5s1. 1.50s2. 1.5 }. { 2. 2s3. 2.0 }.
		{ 2 raisedTo: 70. (2 raisedTo: 70) asScaledDecimal: 2. (2 raisedTo: 70) asFloat } }.
	groups do: [ :group |
		group do: [ :a |
			group do: [ :b |
				self assert: a = b.
				self assert: a hash equals: b hash ] ] ].
	set := Set new.
	groups do: [ :group | set addAll: group ].
	self assert: groups size equals: set size
]

{ #category : #tests }
ValueEqualityTest >> testScaledDecimalsInTheTotalOrder [
	<conforms: 'F-34.3-233'>
	"§34.3 'scaled decimals in the total numeric order against integers, fractions,
	floating-point values, the infinities, and NaN, exactly one of a < b, a = b, and b < a
	holding across kinds' (§1.8.4, D175)."
	| numbers |
	self assert: 1.5s1 < 2.
	self assert: (1 / 3) > 0.33s2.
	self assert: 0.1s1 < 0.1.
	self assert: 1.5s1 < Float infinity.
	self assert: Float infinity negated < -1.5s1.
	self assert: 1.5s1 < Float nan.
	numbers := { 0. 0s2. -0.0. 1. 1s2. 1.5s1. 1.50s2. 3 / 2. 1.5. 0.1s1. 0.1. 1 / 10. 1 / 3.
		0.33s2. -1.5s1. 2 raisedTo: 2000. Float nan. Float infinity. Float infinity negated }.
	numbers do: [ :a |
		numbers do: [ :b | | holding |
			holding := (Array with: a < b with: a = b with: b < a) select: [ :each | each ].
			self assert: 1 equals: holding size.
			self assert: (a <= b) equals: (b < a) not.
			self assert: (a max: b) = (b max: a) ] ]
]
