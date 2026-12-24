"I compare values whose parts are shared or nest deeply (§1.1, §1.7.3, §1.7.4; slice WS-EQ). =, ==,
~= and ~~ look at some 1024 pairs of parts at most before they change to a form that looks at no
more pairs than there are parts, so a value of 200 levels, each holding the one below twice,
compares at once: visited once for each path to it, its innermost part would be visited
2 raisedTo: 200 times. They take no native stack for the nesting, so a value nested 30000
deep compares too, on whichever worker its process runs; in ManyTalk 0.9.1 the first comparison did
not end, and the second ended the whole program on a worker of the parallel executor. What they answer is what the definitions of the two
relations say, whatever the sharing: the operands here differ in it."
Class {
	#name : #ValueComparisonTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #support }
ValueComparisonTest >> shared: anObject [
	"anObject below 200 levels of associations, each with one part as its key and its value."
	| var value |
	value := anObject.
	200 timesRepeat: [ value := value -> value ].
	^ value
]

{ #category : #support }
ValueComparisonTest >> nested: anObject [
	"anObject below 30000 levels of associations, each with its number as its key."
	| var value |
	value := anObject.
	1 to: 30000 do: [ :index | value := index -> value ].
	^ value
]

{ #category : #support }
ValueComparisonTest >> assert: aValue equals: anotherValue identical: aBoolean [
	"The two are =, and == as aBoolean says, by every send of the relations and either way round."
	self assert: aValue = anotherValue.
	self assert: anotherValue = aValue.
	self deny: aValue ~= anotherValue.
	self assert: aValue hash = anotherValue hash.
	self assert: (aValue == anotherValue) == aBoolean.
	self assert: (anotherValue == aValue) == aBoolean.
	self assert: (aValue ~~ anotherValue) == aBoolean not.
	self assert: (aValue perform: #== with: anotherValue) == aBoolean
]

{ #category : #support }
ValueComparisonTest >> assert: aValue differsFrom: anotherValue [
	self deny: aValue = anotherValue.
	self assert: aValue ~= anotherValue.
	self deny: aValue == anotherValue.
	self assert: aValue ~~ anotherValue
]

{ #category : #tests }
ValueComparisonTest >> testSharedParts [
	| value |
	value := self shared: 1.
	self assert: value equals: (self shared: 1) identical: true.
	"One part = and not ==, 200 levels down: so are the whole values."
	self assert: value equals: (self shared: 1.0) identical: false.
	self assert: (self shared: 1 / 2) equals: (self shared: 0.5s1) identical: false.
	self assert: (self shared: 0.0) equals: (self shared: -0.0) identical: false.
	self assert: value differsFrom: (self shared: 2).
	self assert: value differsFrom: value value
]

{ #category : #tests }
ValueComparisonTest >> testSharedPartsOfIdentity [
	"An identity object in a value is compared by identity, by both relations."
	| object |
	object := OrderedCollection new.
	self assert: (self shared: object) equals: (self shared: object) identical: true.
	self assert: (self shared: object) differsFrom: (self shared: OrderedCollection new)
]

{ #category : #tests }
ValueComparisonTest >> testNestedParts [
	| value |
	value := self nested: 0.
	self assert: value equals: (self nested: 0) identical: true.
	self assert: value equals: (self nested: 0.0) identical: false.
	self assert: value differsFrom: (self nested: 1)
]

{ #category : #tests }
ValueComparisonTest >> testNestedPartsInChildren [
	"Comparisons in eight children, which the parallel executor runs on its workers."
	| value copy answers |
	value := self nested: 0.
	copy := self nested: 0.
	answers := (1 to: 8) collect: [ :index | [ value = copy and: [ value == copy ] ] future ].
	answers do: [ :each | self assert: each value ]
]

{ #category : #tests }
ValueComparisonTest >> testPartsOutsideTheKey [
	"= follows the equality key alone and == every field: the links of ReferenceFreeLinkFixture hold
	the shared value in the one, and the nested value outside it."
	| shared link |
	shared := self shared: 1.
	link := ReferenceFreeLinkFixture payload: shared next: (self nested: 0).
	self
		assert: link
		equals: (ReferenceFreeLinkFixture payload: (self shared: 1) next: (self nested: 0))
		identical: true.
	self
		assert: link
		equals: (ReferenceFreeLinkFixture payload: (self shared: 1) next: (self nested: 1))
		identical: false.
	self assert: link differsFrom: (ReferenceFreeLinkFixture payload: (self shared: 2) next: nil)
]

{ #category : #tests }
ValueComparisonTest >> testCollectionsOfSuchValues [
	"The collections compare their elements and keys by =."
	| shared nested copy set dictionary |
	shared := self shared: 1.
	nested := self nested: 0.
	copy := self nested: 0.
	set := Set new.
	set add: shared; add: nested; add: (self shared: 1.0); add: copy.
	self assert: set size equals: 2.
	dictionary := Dictionary new.
	dictionary at: shared put: #shared; at: nested put: #nested.
	self assert: (dictionary at: (self shared: 1)) equals: #shared.
	self assert: (dictionary at: copy) equals: #nested.
	self assert: ({ shared. nested } indexOf: copy) equals: 2.
	self assert: { shared. nested } = { self shared: 1. copy }
]
