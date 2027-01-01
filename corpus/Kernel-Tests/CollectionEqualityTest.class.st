"Two Sets with the same elements are equal, two Bags in which each element occurs as often, and two
Stacks with the same elements in the same order (Pharo's; Foundation §1.1's additional equality), by
the rule that the lists and the dictionaries follow: one class, then the sizes, then the elements. What
their hash follows from, what becomes of one that changes while it is a key, and who may compare."
Class {
	#name : #CollectionEqualityTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
CollectionEqualityTest >> testSetsWithTheSameElementsAreEqual [
	| one other |
	one := Set withAll: #(3 1 2).
	other := Set new: 500.
	#(1 2 3 2) do: [ :each | other add: each ].
	self assert: other equals: one.
	self assert: one equals: other.
	self assert: other hash equals: one hash.
	self assert: one copy equals: one.
	self assert: Set new equals: (Set new: 500).
	self deny: one = (Set withAll: #(1 2)).
	self deny: one = (Set withAll: #(1 2 4)).
	self deny: one = (Set withAll: #(1 2 3 4)).
	self assert: (Set with: (OrderedCollection with: 'a')) equals: (Set with: (OrderedCollection with: 'a'))
]

{ #category : #tests }
CollectionEqualityTest >> testLargeSetsFilledInOtherOrdersAreEqual [
	"Above 64 slots the walk goes in lanes, and two tables of unequal capacity supply their elements in
	unequal orders: neither = nor hash sees it."
	| up down |
	up := Set new.
	down := Set new: 5000.
	1 to: 1000 do: [ :i | up add: i * 7. down add: 1001 - i * 7 ].
	self assert: up equals: down.
	self assert: up hash equals: down hash.
	down remove: 7; add: 8.
	self deny: up = down.
	self deny: down = up
]

{ #category : #tests }
CollectionEqualityTest >> testOneClassIsEqualToItselfAlone [
	"As for an Array and an OrderedCollection, or a Dictionary and an IdentityDictionary, in both
	directions. Nothing else is compared with a Set, a Bag or a Stack by its elements."
	| all |
	all := {
		Set withAll: #(1 2). IdentitySet withAll: #(1 2). DeepCopyNotedSet withAll: #(1 2).
		Bag withAll: #(1 2). DeepCopyIdentityBag withAll: #(1 2). Stack withAll: #(1 2).
		Array with: 1 with: 2. OrderedCollection with: 1 with: 2. nil. 1. 'text' }.
	all keysAndValuesDo: [ :i :one |
		all keysAndValuesDo: [ :j :other |
			self assert: one = other = (i = j) description: one printString , ' = ' , other printString ] ]
]

{ #category : #tests }
CollectionEqualityTest >> testAnIdentitySetComparesTheObjectsThemselves [
	| one other |
	one := OrderedCollection with: 1.
	other := OrderedCollection with: 1.
	self assert: (IdentitySet with: one) equals: (IdentitySet with: one).
	self assert: (IdentitySet with: one) hash equals: (IdentitySet with: one) hash.
	self deny: (IdentitySet with: one) = (IdentitySet with: other).
	self assert: (Set with: one) equals: (Set with: other).
	self assert: (DeepCopyIdentityBag with: one with: one) equals: (DeepCopyIdentityBag with: one with: one).
	self deny: (DeepCopyIdentityBag with: one with: one) = (DeepCopyIdentityBag with: one with: other)
]

{ #category : #tests }
CollectionEqualityTest >> testBagsCountWhatTheyCompare [
	| one |
	one := Bag withAll: #(1 1 2).
	self assert: one equals: (Bag withAll: #(1 2 1)).
	self assert: one hash equals: (Bag withAll: #(2 1 1)) hash.
	self deny: one = (Bag withAll: #(1 2 2)).
	self deny: one = (Bag withAll: #(1 2)).
	self deny: one = (Bag withAll: #(1 1 3)).
	self deny: one hash = (Bag withAll: #(1 2 2)) hash.
	self assert: one copy equals: one.
	self assert: Bag new equals: Bag new.
	self assert: 'hello' asBag equals: 'olleh' asBag
]

{ #category : #tests }
CollectionEqualityTest >> testStacksCompareFromTheTopDown [
	| one |
	one := Stack withAll: #(1 2 3).
	self assert: one equals: (Stack new push: 3; push: 2; push: 1; yourself).
	self assert: one hash equals: (Stack withAll: #(1 2 3)) hash.
	self deny: one = (Stack withAll: #(3 2 1)).
	self deny: one = (Stack withAll: #(1 2)).
	self assert: one copy equals: one
]

{ #category : #tests }
CollectionEqualityTest >> testOneIsFoundByWhatItHolds [
	"As a key and as an element, as a list is."
	| groups |
	groups := Dictionary new.
	groups at: (Set withAll: #(1 2)) put: #pair; at: (Bag withAll: #(1 1)) put: #twice; at: (Stack with: 1) put: #top.
	self assert: #pair equals: (groups at: (Set withAll: #(2 1))).
	self assert: #twice equals: (groups at: (Bag withAll: #(1 1))).
	self assert: #top equals: (groups at: (Stack with: 1)).
	self assert: 2 equals: { Set with: 1. Set with: 1. Set with: 2 } asSet size.
	self assert: ({ Set with: 1. Set with: 2 } includes: (Set with: 2)).
	self assert: 2 equals: ({ Set with: 1. Set with: 2 } indexOf: (Set with: 2)).
	self assert: (Set with: (Set with: 1 with: 2)) equals: (Set with: (Set with: 2 with: 1)).
	self assert: 2 equals: (IdentitySet with: (Set with: 1) with: (Set with: 1)) size
]

{ #category : #tests }
CollectionEqualityTest >> testOneThatChangesAsAnElementIsFoundAfterRehash [
	| outer inner |
	inner := Set with: 1.
	outer := Set with: inner.
	inner add: 2.
	self deny: (outer includes: inner).
	self deny: (outer includes: (Set with: 1)).
	self assert: outer size equals: 1.
	outer rehash.
	self assert: (outer includes: inner).
	self assert: (outer includes: (Set with: 2 with: 1))
]

{ #category : #tests }
CollectionEqualityTest >> testOneThatHoldsItselfEqualsItself [
	"Its hash does not end, as that of an OrderedCollection which holds itself."
	| set bag stack |
	set := Set new.
	set add: set.
	bag := Bag new.
	bag add: bag.
	stack := Stack new.
	stack push: stack.
	{ set. bag. stack } do: [ :each |
		self assert: each = each.
		self deny: each = each class new ]
]

{ #category : #tests }
CollectionEqualityTest >> testUnequalSizesAskNoElement [
	| elements |
	elements := (1 to: 10) collect: [ :i | HashNotingFixture number: i ].
	#(#Set #Bag #Stack) do: [ :name | | class all few before |
		class := Smalltalk at: name.
		all := class withAll: elements.
		few := class withAll: (elements copyFrom: 1 to: 9).
		before := elements inject: 0 into: [ :sum :each | sum + each asked ].
		self deny: all = few.
		self deny: few = all.
		self deny: all = 1.
		self assert: before equals: (elements inject: 0 into: [ :sum :each | sum + each asked ]) ]
]

{ #category : #tests }
CollectionEqualityTest >> testComparingAndHashingReadWhatIsCompared [
	"A Set that moved away with its region is not compared, on either side, as it is not read."
	{ Set. Bag. Stack } do: [ :class | | region moved |
		region := OwnedRegion create.
		moved := region allocateDuring: [ class with: 1 ].
		(Actor spawn: OrderedCollection) reference send: #add: with: (TransferArgument root: moved unit: (TransferUnit define: region)).
		self should: [ moved = (class with: 1) ] raise: OwnershipError.
		self should: [ (class with: 1) = moved ] raise: OwnershipError.
		self should: [ moved hash ] raise: OwnershipError ]
]

{ #category : #tests }
CollectionEqualityTest >> testOneInASharedRegionIsComparedAsAnyOther [
	| region shared |
	region := SharedRegion create.
	shared := region allocateDuring: [ Set with: 1 with: 2 ].
	self assert: shared equals: (Set with: 2 with: 1).
	self assert: (Set with: 2 with: 1) equals: shared.
	self assert: shared hash equals: (Set with: 2 with: 1) hash.
	Transaction atomic: [
		shared add: 3.
		self deny: shared = (Set with: 2 with: 1) ].
	self assert: shared equals: (Set with: 3 with: 2 with: 1)
]
