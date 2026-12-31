"I am the abstract root of the owned, mutable identity collections, under Iterable (ADR-010).
Every instance lives in one owned region (spec §4.3); enumeration is sequential in the
enumerating process; the callback blocks are ordinary local block input (§6.9.11), invoked
synchronously, never boundary-invoked. My do: is an immutable read of the receiver, so the
derived protocol inherited from Iterable (detect:, inject:into:, includes:, ...) is an immutable
read too and enumeration is repeatable while I am not mutated: the second tier of the contract.
Subclasses implement do:, add: and remove:ifAbsent:; everything else is derived from do: unless
a subclass has something faster. collect: and select: answer collections of my species. What
the contract leaves out lives here: size, isEmpty, notEmpty, anyOne, add:/remove:, the
conversions, readStream and sorted:. Element equality in includes:, remove:ifAbsent: and
friends is = (the hashed collections use hash and =; the identity variants identityHash and
==). Since slice WS-L1c (the library audit's L1c table, D174) the everyday derived protocol is
here too, each method written in terms of do:, add: and the species' withAll: — the tests
ifEmpty:, ifNotEmpty:, isNotEmpty, includesAll:, includesAny:; detect:ifFound:ifNone:, fold:,
reduce:, sum, sum:, detectSum:, max, min, detectMax:, detectMin:, average; collect:thenSelect:,
select:thenCollect:, flatCollect:, flattened, groupedBy:; difference:, intersection:, union:;
asBag, asByteArray, asSortedCollection, asSortedCollection:, asDictionary; rehash — and
ValueSequence repeats it for the values. Bag, SortedCollection and Stack are mine too.

The parallel protocol — parallelCollect:, parallelDo:, parallelCollectTransfer:,
parallelReduceFixed:initial: and parallelReduce:initial:, each with an under: form taking one
plan (ADR-013) — is Kernel-Structured's, extensions of mine and of ValueSequence (spec §11–12;
ADR-018 F): every callback invocation is a structured child of the invoking process, and the
operation settles every child before it answers or delivers one aggregate failure. Outside a
transaction a failure may cancel the unfinished siblings as soon as it is established, without
waiting for earlier positions (§20.12.2). Inside Transaction atomic: the collections and the
reductions are transaction-compatible, parallelCollectTransfer: excepted (§11.9.6): each
invocation is a closed child transaction, established in logical order — a success merged into
the transaction, a failure or a cancellation discarded with its allocations, the aggregate
recoverable inside the transaction (§20.1–20.10; ADR-020 H; Transaction's class comment).
Since slice WS-F4.2 (M6b, ADR-020 J.2) later members run ahead of their predecessors'
establishment as candidates — up to manytalk --speculation-window positions past the earliest
unestablished one, 16 by default —, each validated when its turn comes: one whose view its
predecessors' outcomes contradict is discarded and runs again, invisibly, so the outcomes are
those of running the members one after another in logical order, which a window of 0 still does
(M6a, J.1).

The consequence for long-running or irregular work (§20.12.3): neither form promises a bounded
failure-response latency, and a transaction-compatible collection adds a dependency. A later
invocation's failure is established only once every earlier invocation's outcome has been, so a
failure that invocation 2 reaches at once is delivered — and cancels its unfinished siblings — only
after invocation 1 finishes, however long that takes (§20.12.2); running ahead lets invocation 2's
work overlap invocation 1's, not its failure be delivered earlier, and with a window of 0 invocation
2 does not even start before invocation 1 is established. A program that wants an early failure
response from independent work runs it outside the transaction, or splits a long invocation into
shorter ones; one whose invocations share state that must commit together, or not at all, pays for
that guarantee with this delay. The programming-model example 24 (Example24FailureAwaitsPredecessor)
shows the delay beside the same invocations outside a transaction, and example 25
(Example25ScheduleDependentFailures) that which failures an aggregate reports depends on the
schedule, in either form, while their order — by position — does not (§20.12.4)."
Class {
	#name : #Collection,
	#superclass : #Iterable,
	#category : 'Kernel-Collections'
}

{ #category : #'instance creation' }
Collection class >> with: anObject [
	^ self new add: anObject; yourself
]

{ #category : #'instance creation' }
Collection class >> with: firstObject with: secondObject [
	^ self new add: firstObject; add: secondObject; yourself
]

{ #category : #'instance creation' }
Collection class >> with: firstObject with: secondObject with: thirdObject [
	^ self new add: firstObject; add: secondObject; add: thirdObject; yourself
]

{ #category : #'instance creation' }
Collection class >> with: firstObject with: secondObject with: thirdObject with: fourthObject [
	^ self new add: firstObject; add: secondObject; add: thirdObject; add: fourthObject; yourself
]

{ #category : #'instance creation' }
Collection class >> withAll: aCollection [
	^ self new addAll: aCollection; yourself
]

{ #category : #adding }
Collection >> add: anObject [
	self subclassResponsibility
]

{ #category : #adding }
Collection >> addAll: aCollection [
	aCollection do: [ :each | self add: each ].
	^ aCollection
]

{ #category : #removing }
Collection >> remove: anObject [
	^ self remove: anObject ifAbsent: [ self error: 'Object is not in the collection' ]
]

{ #category : #removing }
Collection >> remove: anObject ifAbsent: aBlock [
	self subclassResponsibility
]

{ #category : #removing }
Collection >> removeAll: aCollection [
	aCollection do: [ :each | self remove: each ].
	^ aCollection
]

{ #category : #enumerating }
Collection >> collect: aBlock [
	"A new collection of my species holding aBlock's result for each element (ADR-010:
	collections preserve their kind). An immutable read of the receiver."
	| result |
	result := self species new.
	self do: [ :each | result add: (aBlock value: each) ].
	^ result
]

{ #category : #enumerating }
Collection >> select: aBlock [
	"A new collection of my species holding the elements for which aBlock answers true. An
	immutable read of the receiver."
	| result |
	result := self species new.
	self do: [ :each | (aBlock value: each) ifTrue: [ result add: each ] ].
	^ result
]

{ #category : #accessing }
Collection >> size [
	"The number of elements; counted through do: unless a subclass knows. Not part of the
	Iterable contract (ADR-010): streams have no size."
	| var count |
	count := 0.
	self do: [ :each | count := count + 1 ].
	^ count
]

{ #category : #accessing }
Collection >> anyOne [
	self do: [ :each | ^ each ].
	^ self error: 'Collection is empty'
]

{ #category : #testing }
Collection >> isEmpty [
	^ self size = 0
]

{ #category : #testing }
Collection >> notEmpty [
	^ self isEmpty not
]

{ #category : #testing }
Collection >> isEmptyOrNil [
	^ self isEmpty
]

{ #category : #testing }
Collection >> occurrencesOf: anObject [
	^ self count: [ :each | each = anObject ]
]

{ #category : #testing }
Collection >> isCollection [
	^ true
]

{ #category : #testing }
Collection >> isSequenceable [
	^ false
]

{ #category : #accessing }
Collection >> species [
	^ self class
]

{ #category : #copying }
Collection >> copyWith: anObject [
	^ self copy add: anObject; yourself
]

{ #category : #sorting }
Collection >> sorted: sortBlock [
	"A new Array of my elements ordered by the two-argument sortBlock, which answers true when
	its first argument may precede its second; a stable merge sort. Pure with respect to the
	receiver: nothing is sorted in place (in-place sort: is a compatibility-parcel candidate,
	docs/use/compatibility-plan.md row 19; SortedCollection keeps its elements in order)."
	^ self asArray sorted: sortBlock
]

{ #category : #sorting }
Collection >> sorted [
	"A new Array of my elements in ascending order of <=."
	^ self sorted: [ :a :b | a <= b ]
]

{ #category : #converting }
Collection >> asArray [
	| result var index |
	result := Array new: self size.
	index := 0.
	self do: [ :each | result at: (index := index + 1) put: each ].
	^ result
]

{ #category : #converting }
Collection >> asLiteralArray [
	"The LiteralArray with my elements, == to the literal written with them; ValueConstructionError
	when one of them is nothing a literal may hold (spec §1.11), such as an Array."
	^ LiteralArray withAll: self
]

{ #category : #converting }
Collection >> asOrderedCollection [
	^ OrderedCollection withAll: self
]

{ #category : #converting }
Collection >> asSet [
	^ Set withAll: self
]

{ #category : #converting }
Collection >> asIdentitySet [
	^ IdentitySet withAll: self
]

{ #category : #printing }
Collection >> printOn: aStream [
	super printOn: aStream.
	self printElementsOn: aStream
]

{ #category : #printing }
Collection >> printElementsOn: aStream [
	aStream nextPut: $(.
	self do: [ :each | aStream print: each ] separatedBy: [ aStream space ].
	aStream nextPut: $)
]

{ #category : #testing }
Collection >> isNotEmpty [
	"Pharo's name for notEmpty."
	^ self notEmpty
]

{ #category : #testing }
Collection >> ifEmpty: emptyBlock [
	"The value of emptyBlock when I am empty, else myself (Pharo's)."
	^ self isEmpty ifTrue: [ emptyBlock value ] ifFalse: [ self ]
]

{ #category : #testing }
Collection >> ifNotEmpty: notEmptyBlock [
	"The value of notEmptyBlock, given me when it takes an argument, unless I am empty; else
	myself (Pharo's)."
	^ self isEmpty ifTrue: [ self ] ifFalse: [ notEmptyBlock cull: self ]
]

{ #category : #testing }
Collection >> ifEmpty: emptyBlock ifNotEmpty: notEmptyBlock [
	"The value of emptyBlock when I am empty, else that of notEmptyBlock, given me when it takes an
	argument (Pharo's)."
	^ self isEmpty ifTrue: [ emptyBlock value ] ifFalse: [ notEmptyBlock cull: self ]
]

{ #category : #testing }
Collection >> includesAll: aCollection [
	"Whether I include every element of aCollection (vacuously when it is empty)."
	aCollection do: [ :each | (self includes: each) ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #testing }
Collection >> includesAny: aCollection [
	"Whether I include at least one element of aCollection."
	aCollection do: [ :each | (self includes: each) ifTrue: [ ^ true ] ].
	^ false
]

{ #category : #enumerating }
Collection >> detect: aBlock ifFound: foundBlock [
	"The value of foundBlock with the first element for which aBlock answers true, or nil when
	there is none (Pharo's)."
	^ self detect: aBlock ifFound: foundBlock ifNone: [ nil ]
]

{ #category : #enumerating }
Collection >> detect: aBlock ifFound: foundBlock ifNone: exceptionBlock [
	"The value of foundBlock with the first element for which aBlock answers true, else the value
	of exceptionBlock (Pharo's)."
	self do: [ :each | (aBlock value: each) ifTrue: [ ^ foundBlock cull: each ] ].
	^ exceptionBlock value
]

{ #category : #enumerating }
Collection >> collect: collectBlock thenSelect: selectBlock [
	"The values of collectBlock for my elements that selectBlock accepts: collect:, then select:
	on its answer (Pharo's)."
	^ (self collect: collectBlock) select: selectBlock
]

{ #category : #enumerating }
Collection >> select: selectBlock thenCollect: collectBlock [
	"The values of collectBlock for my elements that selectBlock accepts: select:, then collect:
	on its answer (Pharo's)."
	^ (self select: selectBlock) collect: collectBlock
]

{ #category : #enumerating }
Collection >> flatCollect: aBlock [
	"The elements of the collections aBlock answers for my elements, one level flattened, in a
	collection of my species (Pharo's)."
	| flat |
	flat := OrderedCollection new.
	self do: [ :each | flat addAll: (aBlock value: each) ].
	^ self speciesWithAll: flat
]

{ #category : #enumerating }
Collection >> flattened [
	"My elements as an Array with every collection among them replaced by its own elements,
	flattened, however deep they nest; Strings and Symbols are elements, not collections
	(Pharo's)."
	| flat |
	flat := OrderedCollection new.
	self flattenInto: flat.
	^ flat asArray
]

{ #category : #private }
Collection >> flattenInto: anOrderedCollection [
	self do: [ :each |
		(each isCollection and: [ each isString not ])
			ifTrue: [ each flattenInto: anOrderedCollection ]
			ifFalse: [ anOrderedCollection add: each ] ]
]

{ #category : #enumerating }
Collection >> groupedBy: aBlock [
	"A Dictionary from each value aBlock answers for my elements to the collection, of my species,
	of the elements it answered it for, in the order do: supplies them (Pharo's)."
	| groups result |
	groups := Dictionary new.
	self do: [ :each | (groups at: (aBlock value: each) ifAbsentPut: [ OrderedCollection new ]) add: each ].
	result := Dictionary new.
	groups keysAndValuesDo: [ :key :group | result at: key put: (self speciesWithAll: group) ].
	^ result
]

{ #category : #'set operations' }
Collection >> difference: aCollection [
	"My elements that aCollection does not include, as reject: answers them (Pharo's)."
	^ self reject: [ :each | aCollection includes: each ]
]

{ #category : #'set operations' }
Collection >> intersection: aCollection [
	"My elements that aCollection includes, each once, in the order do: supplies them, in a
	collection of my species (Pharo's, in a defined order). A nil element is refused, as a Set
	refuses it."
	| seen kept |
	seen := Set new.
	kept := OrderedCollection new.
	self do: [ :each |
		((seen includes: each) not and: [ aCollection includes: each ]) ifTrue: [
			seen add: each.
			kept add: each ] ].
	^ self speciesWithAll: kept
]

{ #category : #'set operations' }
Collection >> union: aCollection [
	"My elements and then aCollection's, each once, in a collection of my species (Pharo's, in a
	defined order). A nil element is refused, as a Set refuses it."
	| seen kept |
	seen := Set new.
	kept := OrderedCollection new.
	self do: [ :each | (seen includes: each) ifFalse: [ seen add: each. kept add: each ] ].
	aCollection do: [ :each | (seen includes: each) ifFalse: [ seen add: each. kept add: each ] ].
	^ self speciesWithAll: kept
]

{ #category : #private }
Collection >> speciesWithAll: aCollection [
	"A new collection of my species holding aCollection's elements: what the derived collections
	of flatCollect:, groupedBy:, intersection: and union: are built with. SortedCollection keeps
	its sort block; Stack its order."
	^ self species withAll: aCollection
]

{ #category : #arithmetic }
Collection >> detectSum: aBlock [
	"The sum of aBlock's values for my elements, 0 when I am empty (Pharo's)."
	^ self inject: 0 into: [ :sum :each | sum + (aBlock value: each) ]
]

{ #category : #arithmetic }
Collection >> sum: aBlock [
	"The sum of aBlock's values for my elements, the first value the start, so that values
	without a zero of their own (Points) sum too; 0 when I am empty."
	| var sum var first |
	sum := 0.
	first := true.
	self do: [ :each |
		first
			ifTrue: [
				first := false.
				sum := aBlock value: each ]
			ifFalse: [ sum := sum + (aBlock value: each) ] ].
	^ sum
]

{ #category : #arithmetic }
Collection >> sum [
	"The sum of my elements, 0 when I am empty (Pharo's)."
	^ self sum: [ :each | each ]
]

{ #category : #arithmetic }
Collection >> max [
	"My largest element by max: (Pharo's); an Error when I am empty."
	^ self fold: [ :a :b | a max: b ]
]

{ #category : #arithmetic }
Collection >> min [
	"My smallest element by min: (Pharo's); an Error when I am empty."
	^ self fold: [ :a :b | a min: b ]
]

{ #category : #arithmetic }
Collection >> detectMax: aBlock [
	"The element for which aBlock answers the largest value, the first of them on a tie; nil when
	I am empty (Pharo's)."
	| var best var bestValue var first |
	best := nil.
	bestValue := nil.
	first := true.
	self do: [ :each |
		| value |
		value := aBlock value: each.
		(first or: [ value > bestValue ]) ifTrue: [
			first := false.
			best := each.
			bestValue := value ] ].
	^ best
]

{ #category : #arithmetic }
Collection >> detectMin: aBlock [
	"The element for which aBlock answers the smallest value, the first of them on a tie; nil
	when I am empty (Pharo's)."
	| var best var bestValue var first |
	best := nil.
	bestValue := nil.
	first := true.
	self do: [ :each |
		| value |
		value := aBlock value: each.
		(first or: [ value < bestValue ]) ifTrue: [
			first := false.
			best := each.
			bestValue := value ] ].
	^ best
]

{ #category : #arithmetic }
Collection >> average [
	"The arithmetic mean of my elements, their sum divided by their number (Pharo's): exact for
	integers, a Fraction where the division is not; an Error when I am empty."
	self isEmpty ifTrue: [ ^ self error: 'Collection is empty' ].
	^ self sum / self size
]

{ #category : #enumerating }
Collection >> fold: binaryBlock [
	"The fold of my elements without a start value: binaryBlock with the first two, then with
	its value and the next element, and so on (Pharo's and VisualWorks'); my only element when
	there is one, an Error when I am empty."
	| var result var first |
	result := nil.
	first := true.
	self do: [ :each |
		first
			ifTrue: [
				first := false.
				result := each ]
			ifFalse: [ result := binaryBlock value: result value: each ] ].
	first ifTrue: [ ^ self error: 'Collection is empty' ].
	^ result
]

{ #category : #enumerating }
Collection >> reduce: binaryBlock [
	"Pharo's name for fold:."
	^ self fold: binaryBlock
]

{ #category : #converting }
Collection >> asBag [
	^ Bag withAll: self
]

{ #category : #converting }
Collection >> asByteArray [
	"A ByteArray of my elements, which are Integers from 0 to 255."
	^ ByteArray withAll: self
]

{ #category : #converting }
Collection >> asSortedCollection [
	"A SortedCollection of my elements in ascending order of <=."
	^ SortedCollection withAll: self
]

{ #category : #converting }
Collection >> asSortedCollection: aSortBlock [
	"A SortedCollection of my elements ordered by aSortBlock."
	^ (SortedCollection sortBlock: aSortBlock) addAll: self; yourself
]

{ #category : #converting }
Collection >> asDictionary [
	"A Dictionary of my elements, which are Associations (Pharo's)."
	| result |
	result := Dictionary new.
	self do: [ :each | result add: each ].
	^ result
]

{ #category : #hashing }
Collection >> rehash [
	"Re-establish the hashing invariants (ANSI): nothing to do where nothing is hashed; the hashed
	collections place their members again."
	^ self
]
