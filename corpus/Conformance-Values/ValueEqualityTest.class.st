"Conformance tests for the value block of spec §34.3 (rows F-34.3-047 to F-34.3-054, with
F-34.3-189 and F-34.3-190 from the specification's revision of 2026-10-19): nominal domains,
derived hashing, identity-bearing values, replaceable behaviour versus the protected semantic
core, descriptor immutability, completion validation and the privileged numeric domain, whose
equal values of different classes stay distinguishable. Each test names its rows with
<conforms: 'ID'> pragmas."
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
	self should: [ descriptor instVarAt: 2 put: #(x y z) ] raise: ImmutableError.
	self should: [ descriptor equalityKey at: 1 put: #y ] raise: ImmutableError.
	"A new declaration under the same name is a new class; the existing class and its values
	are untouched and the global binding is not rebound implicitly (§1.10, §28.6)."
	replacement := ValueClass named: #ConformancePoint fields: #(x y z) equalityKey: #(x y z).
	self deny: replacement == ConformancePoint.
	self assert: (Smalltalk at: #ConformancePoint) == ConformancePoint.
	self assert: existing class == ConformancePoint.
	self assert: ConformancePoint valueDescriptor fieldNames = #(x y).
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
	| pairs |
	"§34.3 'cross-class value equality (1 = 1/1) with class-sensitive and reflective operations
	(non-substitution)' (§1.1: value equality does not imply equal classes or interchangeable
	reflective representations; §1.8: the protected numeric domain). 1 / 1 is the integer 1 in the
	kernel, so the cross-class pairs are an integer and the exactly equal Float, a Fraction and the
	exactly equal Float, and a LargeInteger and its exact Float: each pair is equal and equally
	hashed, and its class, its class tests and its printed form still tell the two apart."
	self assert: 1 = (1 / 1).
	self assert: (1 / 1) class == SmallInteger.
	pairs := Array with: 4 -> 4.0 with: (1 / 2) -> 0.5 with: (2 raisedTo: 64) -> (2 raisedTo: 64) asFloat.
	pairs do: [ :pair |
		self assert: pair key = pair value.
		self assert: pair key hash = pair value hash.
		self deny: pair key class == pair value class.
		self deny: pair key printString = pair value printString ].
	self assert: (4 isKindOf: Integer).
	self deny: (4.0 isKindOf: Integer).
	self assert: ((1 / 2) isKindOf: Fraction).
	self deny: (0.5 isKindOf: Fraction)
]
