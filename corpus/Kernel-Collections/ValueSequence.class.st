"I am the abstract value root of the immutable indexable sequences: Interval and
LiteralArray (the class of #( ... ), spec §1.11) here, String, Symbol and ByteArray in Kernel-Text (spec §33.1 distinguishes immutable sequences from the
owned mutable collections, which descend from Collection). I am the value-branch root of the
Iterable contract (ADR-010): the specification puts every object in exactly one branch (§1), so
I cannot share a superclass with Iterable and repeat its protocol method by method instead, the
same dozen methods defined in terms of do: (do:separatedBy:, detect:, detect:ifNone:,
inject:into:, anySatisfy:, allSatisfy:, noneSatisfy:, count:, includes:, reject:); the shared
contract test IterableContractTest keeps the two roots aligned. Being a value, my do: is pure
and enumeration is always repeatable: the first tier of the contract. Subclasses implement at:
and size (and species, the class that withAll: builds results with); collect: and select:
answer new sequences (isCollection is true). Being values, my instances have no at:put:;
derived sequences are new values built through the species' builder. Since slice WS-L1c (the
library audit's L1c table) I repeat, for the values, the everyday protocol Collection and
SequenceableCollection gained there — the tests, the folds and sums, the set operations, the
copying and searching of ANSI's <sequencedReadableCollection> (copyReplaceAll:with:,
indexOfSubCollection:startingAt:, findFirst:, reverse, ...), sorted and sorted:, the conversions
asBag, asSortedCollection and asDictionary —, each answering a sequence of my species where a
sequence is answered (a String's are Strings, an Interval's Arrays)."
Class {
	#name : #ValueSequence,
	#superclass : #ValueObject,
	#kind : #abstract,
	#category : 'Kernel-Collections'
}

{ #category : #accessing }
ValueSequence >> at: index [
	self subclassResponsibility
]

{ #category : #accessing }
ValueSequence >> size [
	self subclassResponsibility
]

{ #category : #accessing }
ValueSequence >> species [
	"The class whose withAll: builds derived sequences; Array unless a subclass can rebuild
	itself."
	^ Array
]

{ #category : #accessing }
ValueSequence >> first [
	^ self at: 1
]

{ #category : #accessing }
ValueSequence >> last [
	^ self at: self size
]

{ #category : #accessing }
ValueSequence >> indexOf: anObject [
	1 to: self size do: [ :index | (self at: index) = anObject ifTrue: [ ^ index ] ].
	^ 0
]

{ #category : #enumerating }
ValueSequence >> do: aBlock [
	"Evaluate aBlock with each element in index order. Pure: the required method of the
	Iterable contract, always repeatable."
	1 to: self size do: [ :index | aBlock value: (self at: index) ]
]

{ #category : #enumerating }
ValueSequence >> do: aBlock separatedBy: separatorBlock [
	"Evaluate aBlock with each element and separatorBlock between consecutive elements (as
	Iterable >> do:separatedBy:)."
	| var first |
	first := true.
	self do: [ :each |
		first ifTrue: [ first := false ] ifFalse: [ separatorBlock value ].
		aBlock value: each ]
]

{ #category : #enumerating }
ValueSequence >> doWithIndex: aBlock [
	1 to: self size do: [ :index | aBlock value: (self at: index) value: index ]
]

{ #category : #enumerating }
ValueSequence >> keysAndValuesDo: aBlock [
	1 to: self size do: [ :index | aBlock value: index value: (self at: index) ]
]

{ #category : #enumerating }
ValueSequence >> reverseDo: aBlock [
	self size to: 1 by: -1 do: [ :index | aBlock value: (self at: index) ]
]

{ #category : #enumerating }
ValueSequence >> collect: aBlock [
	"An Array of the results; String overrides to answer a String."
	| result |
	result := Array new: self size.
	1 to: self size do: [ :index | result at: index put: (aBlock value: (self at: index)) ].
	^ result
]

{ #category : #enumerating }
ValueSequence >> select: aBlock [
	| selected |
	selected := OrderedCollection new.
	self do: [ :each | (aBlock value: each) ifTrue: [ selected add: each ] ].
	^ self species withAll: selected
]

{ #category : #enumerating }
ValueSequence >> reject: aBlock [
	^ self select: [ :each | (aBlock value: each) not ]
]

{ #category : #enumerating }
ValueSequence >> detect: aBlock ifNone: exceptionBlock [
	self do: [ :each | (aBlock value: each) ifTrue: [ ^ each ] ].
	^ exceptionBlock value
]

{ #category : #enumerating }
ValueSequence >> detect: aBlock [
	^ self detect: aBlock ifNone: [ self error: 'Element not found' ]
]

{ #category : #enumerating }
ValueSequence >> inject: initialValue into: aBlock [
	| var accumulator |
	accumulator := initialValue.
	self do: [ :each | accumulator := aBlock value: accumulator value: each ].
	^ accumulator
]

{ #category : #enumerating }
ValueSequence >> with: aCollection collect: aBlock [
	| result |
	self size = aCollection size ifFalse: [ ^ self error: 'collections must have the same size' ].
	result := Array new: self size.
	1 to: self size do: [ :index | result at: index put: (aBlock value: (self at: index) value: (aCollection at: index)) ].
	^ result
]

{ #category : #enumerating }
ValueSequence >> anySatisfy: aBlock [
	self do: [ :each | (aBlock value: each) ifTrue: [ ^ true ] ].
	^ false
]

{ #category : #enumerating }
ValueSequence >> allSatisfy: aBlock [
	self do: [ :each | (aBlock value: each) ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #enumerating }
ValueSequence >> noneSatisfy: aBlock [
	"Whether aBlock answers false for every element (vacuously when there is none); stops at
	the first true (as Iterable >> noneSatisfy:)."
	self do: [ :each | (aBlock value: each) ifTrue: [ ^ false ] ].
	^ true
]

{ #category : #enumerating }
ValueSequence >> count: aBlock [
	^ self inject: 0 into: [ :sum :each | (aBlock value: each) ifTrue: [ sum + 1 ] ifFalse: [ sum ] ]
]

{ #category : #testing }
ValueSequence >> isEmpty [
	^ self size = 0
]

{ #category : #testing }
ValueSequence >> notEmpty [
	^ self size > 0
]

{ #category : #testing }
ValueSequence >> isEmptyOrNil [
	^ self isEmpty
]

{ #category : #testing }
ValueSequence >> includes: anObject [
	^ (self indexOf: anObject) > 0
]

{ #category : #testing }
ValueSequence >> isCollection [
	"True: a value sequence is a repeatable collection in the sense of ADR-010, though not a
	Collection by class."
	^ true
]

{ #category : #testing }
ValueSequence >> isIterable [
	^ true
]

{ #category : #testing }
ValueSequence >> isStream [
	^ false
]

{ #category : #testing }
ValueSequence >> isSequenceable [
	^ true
]

{ #category : #testing }
ValueSequence >> beginsWith: aSequence [
	aSequence size > self size ifTrue: [ ^ false ].
	1 to: aSequence size do: [ :index | (self at: index) = (aSequence at: index) ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #testing }
ValueSequence >> endsWith: aSequence [
	| offset |
	offset := self size - aSequence size.
	offset < 0 ifTrue: [ ^ false ].
	1 to: aSequence size do: [ :index | (self at: offset + index) = (aSequence at: index) ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #copying }
ValueSequence >> copyFrom: start to: stop [
	| selected |
	selected := OrderedCollection new.
	start to: stop do: [ :index | selected add: (self at: index) ].
	^ self species withAll: selected
]

{ #category : #copying }
ValueSequence >> , aSequence [
	| joined |
	(aSequence class == LiteralArray or: [ (aSequence isKindOf: Collection) or: [ InvalidArgument isAnswerOf: aSequence to: #do: ] ]) ifFalse: [ ^ self refuseToJoin: aSequence ].
	joined := OrderedCollection new.
	self do: [ :each | joined add: each ].
	aSequence do: [ :each | joined add: each ].
	^ self species withAll: joined
]

{ #category : #private }
ValueSequence >> refuseToJoin: anObject [
	^ InvalidArgument signal: '#, takes a collection' not: anObject
]

{ #category : #copying }
ValueSequence >> copyWith: anObject [
	^ self , (Array with: anObject)
]

{ #category : #copying }
ValueSequence >> allButFirst [
	^ self copyFrom: 2 to: self size
]

{ #category : #copying }
ValueSequence >> allButLast [
	^ self copyFrom: 1 to: self size - 1
]

{ #category : #copying }
ValueSequence >> reversed [
	| reversed |
	reversed := OrderedCollection new.
	self reverseDo: [ :each | reversed add: each ].
	^ self species withAll: reversed
]

{ #category : #converting }
ValueSequence >> asArray [
	^ Array withAll: self
]

{ #category : #converting }
ValueSequence >> asLiteralArray [
	"As Collection >> asLiteralArray."
	^ LiteralArray withAll: self
]

{ #category : #converting }
ValueSequence >> asOrderedCollection [
	^ OrderedCollection withAll: self
]

{ #category : #converting }
ValueSequence >> asSet [
	^ Set withAll: self
]

{ #category : #converting }
ValueSequence >> readStream [
	^ ReadStream on: self
]

{ #category : #printing }
ValueSequence >> printElementsOn: aStream [
	aStream nextPut: $(.
	self do: [ :each | aStream print: each ] separatedBy: [ aStream space ].
	aStream nextPut: $)
]

{ #category : #'random numbers' }
ValueSequence >> atRandom [
	"An element drawn from the current process's default generator (Random class >> default;
	Pharo's); an error for an empty sequence."
	^ self atRandom: Random default
]

{ #category : #'random numbers' }
ValueSequence >> atRandom: aRandom [
	"An element drawn from aRandom."
	self isEmpty ifTrue: [ ^ self error: 'atRandom of an empty sequence' ].
	^ self at: (aRandom nextInt: self size)
]

{ #category : #'random numbers' }
ValueSequence >> shuffled [
	"A sequence of the species with the elements in an order drawn from the current process's
	default generator (Pharo's)."
	^ self shuffledBy: Random default
]

{ #category : #'random numbers' }
ValueSequence >> shuffledBy: aRandom [
	"A sequence of the species with the elements in an order drawn from aRandom, as
	SequenceableCollection >> shuffledBy: draws it."
	^ self species withAll: (self asArray shuffledBy: aRandom)
]

{ #category : #accessing }
ValueSequence >> indexOf: anObject ifAbsent: exceptionBlock [
	"The index of the first element = anObject, else the value of exceptionBlock (ANSI)."
	1 to: self size do: [ :index | (self at: index) = anObject ifTrue: [ ^ index ] ].
	^ exceptionBlock value
]

{ #category : #accessing }
ValueSequence >> at: index ifAbsent: exceptionBlock [
	"The element at index, or the value of exceptionBlock when index is not from 1 to my size
	(ANSI)."
	^ (index between: 1 and: self size)
		ifTrue: [ self at: index ]
		ifFalse: [ exceptionBlock value ]
]

{ #category : #accessing }
ValueSequence >> after: target [
	"The element after the first one = target (ANSI); an Error when target is absent or last."
	| index |
	index := self indexOf: target.
	index = 0 ifTrue: [ ^ self error: 'Object is not in the collection' ].
	index = self size ifTrue: [ ^ self error: 'no element after the last' ].
	^ self at: index + 1
]

{ #category : #accessing }
ValueSequence >> before: target [
	"The element before the first one = target (ANSI); an Error when target is absent or first."
	| index |
	index := self indexOf: target.
	index = 0 ifTrue: [ ^ self error: 'Object is not in the collection' ].
	index = 1 ifTrue: [ ^ self error: 'no element before the first' ].
	^ self at: index - 1
]

{ #category : #accessing }
ValueSequence >> findFirst: aBlock [
	"The index of the first element for which aBlock answers true, 0 when there is none (ANSI)."
	1 to: self size do: [ :index | (aBlock value: (self at: index)) ifTrue: [ ^ index ] ].
	^ 0
]

{ #category : #accessing }
ValueSequence >> findLast: aBlock [
	"The index of the last element for which aBlock answers true, 0 when there is none (ANSI)."
	self size to: 1 by: -1 do: [ :index | (aBlock value: (self at: index)) ifTrue: [ ^ index ] ].
	^ 0
]

{ #category : #accessing }
ValueSequence >> indexOfSubCollection: aSubCollection startingAt: anIndex [
	"The index of the first occurrence of aSubCollection's elements among mine, at anIndex or
	later, compared by =; 0 when there is none (ANSI)."
	^ self indexOfSubCollection: aSubCollection startingAt: anIndex ifAbsent: [ 0 ]
]

{ #category : #accessing }
ValueSequence >> indexOfSubCollection: aSubCollection startingAt: anIndex ifAbsent: exceptionBlock [
	"The index of the first occurrence of aSubCollection's elements among mine, at anIndex or
	later, compared by =, anIndex itself for an empty aSubCollection; else the value of
	exceptionBlock (ANSI)."
	anIndex to: self size - aSubCollection size + 1 do: [ :start |
		(self hasSubCollection: aSubCollection at: start) ifTrue: [ ^ start ] ].
	^ exceptionBlock value
]

{ #category : #private }
ValueSequence >> hasSubCollection: aSubCollection at: start [
	"Whether aSubCollection's elements are mine from start on; the caller keeps them within me."
	1 to: aSubCollection size do: [ :offset |
		(self at: start + offset - 1) = (aSubCollection at: offset) ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #enumerating }
ValueSequence >> withIndexDo: aBlock [
	"Pharo's name for doWithIndex:."
	^ self doWithIndex: aBlock
]

{ #category : #enumerating }
ValueSequence >> with: aCollection do: aBlock [
	"aBlock with my elements and aCollection's at the same index, which must be as many (ANSI)."
	self size = aCollection size ifFalse: [ ^ self error: 'collections must have the same size' ].
	1 to: self size do: [ :index | aBlock value: (self at: index) value: (aCollection at: index) ]
]

{ #category : #enumerating }
ValueSequence >> from: start to: stop do: aBlock [
	"aBlock with each of my elements from index start to stop (ANSI)."
	start to: stop do: [ :index | aBlock value: (self at: index) ]
]

{ #category : #enumerating }
ValueSequence >> from: start to: stop keysAndValuesDo: aBlock [
	"aBlock with each index from start to stop and my element there (ANSI)."
	start to: stop do: [ :index | aBlock value: index value: (self at: index) ]
]

{ #category : #enumerating }
ValueSequence >> withIndexCollect: aBlock [
	"aBlock's values for each element and its index, as collect: answers them (Pharo's)."
	| var index |
	index := 0.
	^ self collect: [ :each | aBlock value: each value: (index := index + 1) ]
]

{ #category : #enumerating }
ValueSequence >> collectWithIndex: aBlock [
	"Pharo's other name for withIndexCollect:."
	^ self withIndexCollect: aBlock
]

{ #category : #enumerating }
ValueSequence >> pairsDo: aBlock [
	"aBlock with my first and second elements, then the third and fourth, and so on; an odd last
	element is left out (Pharo's)."
	1 to: self size // 2 do: [ :pair | aBlock value: (self at: pair * 2 - 1) value: (self at: pair * 2) ]
]

{ #category : #enumerating }
ValueSequence >> detect: aBlock ifFound: foundBlock [
	"The value of foundBlock with the first element for which aBlock answers true, or nil when
	there is none (Pharo's)."
	^ self detect: aBlock ifFound: foundBlock ifNone: [ nil ]
]

{ #category : #enumerating }
ValueSequence >> detect: aBlock ifFound: foundBlock ifNone: exceptionBlock [
	"The value of foundBlock with the first element for which aBlock answers true, else the value
	of exceptionBlock (Pharo's)."
	self do: [ :each | (aBlock value: each) ifTrue: [ ^ foundBlock cull: each ] ].
	^ exceptionBlock value
]

{ #category : #enumerating }
ValueSequence >> collect: collectBlock thenSelect: selectBlock [
	"The values of collectBlock for my elements that selectBlock accepts: collect:, then select:
	on its answer (Pharo's)."
	^ (self collect: collectBlock) select: selectBlock
]

{ #category : #enumerating }
ValueSequence >> select: selectBlock thenCollect: collectBlock [
	"The values of collectBlock for my elements that selectBlock accepts: select:, then collect:
	on its answer (Pharo's)."
	^ (self select: selectBlock) collect: collectBlock
]

{ #category : #enumerating }
ValueSequence >> flatCollect: aBlock [
	"The elements of the collections aBlock answers for my elements, one level flattened, in a
	sequence of my species (Pharo's)."
	| flat |
	flat := OrderedCollection new.
	self do: [ :each | flat addAll: (aBlock value: each) ].
	^ self species withAll: flat
]

{ #category : #enumerating }
ValueSequence >> flattened [
	"My elements as an Array with every collection among them replaced by its own elements,
	flattened, however deep they nest; Strings and Symbols are elements, not collections
	(Pharo's)."
	| flat |
	flat := OrderedCollection new.
	self flattenInto: flat.
	^ flat asArray
]

{ #category : #private }
ValueSequence >> flattenInto: anOrderedCollection [
	self do: [ :each |
		(each isCollection and: [ each isString not ])
			ifTrue: [ each flattenInto: anOrderedCollection ]
			ifFalse: [ anOrderedCollection add: each ] ]
]

{ #category : #enumerating }
ValueSequence >> groupedBy: aBlock [
	"A Dictionary from each value aBlock answers for my elements to the sequence, of my species,
	of the elements it answered it for, in my order (Pharo's)."
	| groups result |
	groups := Dictionary new.
	self do: [ :each | (groups at: (aBlock value: each) ifAbsentPut: [ OrderedCollection new ]) add: each ].
	result := Dictionary new.
	groups keysAndValuesDo: [ :key :group | result at: key put: (self species withAll: group) ].
	^ result
]

{ #category : #enumerating }
ValueSequence >> fold: binaryBlock [
	"The fold of my elements without a start value: binaryBlock with the first two, then with
	its value and the next element, and so on (Pharo's and VisualWorks'); my only element when
	there is one, an Error when I am empty."
	| var result |
	self isEmpty ifTrue: [ ^ self error: 'Collection is empty' ].
	result := self first.
	2 to: self size do: [ :index | result := binaryBlock value: result value: (self at: index) ].
	^ result
]

{ #category : #enumerating }
ValueSequence >> reduce: binaryBlock [
	"Pharo's name for fold:."
	^ self fold: binaryBlock
]

{ #category : #testing }
ValueSequence >> isNotEmpty [
	"Pharo's name for notEmpty."
	^ self notEmpty
]

{ #category : #testing }
ValueSequence >> ifEmpty: emptyBlock [
	"The value of emptyBlock when I am empty, else myself (Pharo's)."
	^ self isEmpty ifTrue: [ emptyBlock value ] ifFalse: [ self ]
]

{ #category : #testing }
ValueSequence >> ifNotEmpty: notEmptyBlock [
	"The value of notEmptyBlock, given me when it takes an argument, unless I am empty; else
	myself (Pharo's)."
	^ self isEmpty ifTrue: [ self ] ifFalse: [ notEmptyBlock cull: self ]
]

{ #category : #testing }
ValueSequence >> ifEmpty: emptyBlock ifNotEmpty: notEmptyBlock [
	"The value of emptyBlock when I am empty, else that of notEmptyBlock, given me when it takes an
	argument (Pharo's)."
	^ self isEmpty ifTrue: [ emptyBlock value ] ifFalse: [ notEmptyBlock cull: self ]
]

{ #category : #testing }
ValueSequence >> occurrencesOf: anObject [
	"How many of my elements are = anObject (ANSI)."
	^ self count: [ :each | each = anObject ]
]

{ #category : #testing }
ValueSequence >> includesAll: aCollection [
	"Whether I include every element of aCollection (vacuously when it is empty)."
	aCollection do: [ :each | (self includes: each) ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #testing }
ValueSequence >> includesAny: aCollection [
	"Whether I include at least one element of aCollection."
	aCollection do: [ :each | (self includes: each) ifTrue: [ ^ true ] ].
	^ false
]

{ #category : #accessing }
ValueSequence >> anyOne [
	"An element of mine, the first; an Error when I am empty."
	self isEmpty ifTrue: [ ^ self error: 'Collection is empty' ].
	^ self first
]

{ #category : #arithmetic }
ValueSequence >> detectSum: aBlock [
	"The sum of aBlock's values for my elements, 0 when I am empty (Pharo's)."
	^ self inject: 0 into: [ :sum :each | sum + (aBlock value: each) ]
]

{ #category : #arithmetic }
ValueSequence >> sum: aBlock [
	"The sum of aBlock's values for my elements, the first value the start, so that values
	without a zero of their own (Points) sum too; 0 when I am empty."
	| var sum |
	self isEmpty ifTrue: [ ^ 0 ].
	sum := aBlock value: self first.
	2 to: self size do: [ :index | sum := sum + (aBlock value: (self at: index)) ].
	^ sum
]

{ #category : #arithmetic }
ValueSequence >> sum [
	"The sum of my elements, 0 when I am empty (Pharo's)."
	^ self sum: [ :each | each ]
]

{ #category : #arithmetic }
ValueSequence >> max [
	"My largest element by max: (Pharo's); an Error when I am empty."
	^ self fold: [ :a :b | a max: b ]
]

{ #category : #arithmetic }
ValueSequence >> min [
	"My smallest element by min: (Pharo's); an Error when I am empty."
	^ self fold: [ :a :b | a min: b ]
]

{ #category : #arithmetic }
ValueSequence >> detectMax: aBlock [
	"The element for which aBlock answers the largest value, the first of them on a tie; nil when
	I am empty (Pharo's)."
	| var best var bestValue |
	self isEmpty ifTrue: [ ^ nil ].
	best := self first.
	bestValue := aBlock value: best.
	2 to: self size do: [ :index |
		| each value |
		each := self at: index.
		value := aBlock value: each.
		value > bestValue ifTrue: [
			best := each.
			bestValue := value ] ].
	^ best
]

{ #category : #arithmetic }
ValueSequence >> detectMin: aBlock [
	"The element for which aBlock answers the smallest value, the first of them on a tie; nil
	when I am empty (Pharo's)."
	| var best var bestValue |
	self isEmpty ifTrue: [ ^ nil ].
	best := self first.
	bestValue := aBlock value: best.
	2 to: self size do: [ :index |
		| each value |
		each := self at: index.
		value := aBlock value: each.
		value < bestValue ifTrue: [
			best := each.
			bestValue := value ] ].
	^ best
]

{ #category : #arithmetic }
ValueSequence >> average [
	"The arithmetic mean of my elements, their sum divided by their number (Pharo's): exact for
	integers, a Fraction where the division is not; an Error when I am empty."
	self isEmpty ifTrue: [ ^ self error: 'Collection is empty' ].
	^ self sum / self size
]

{ #category : #'set operations' }
ValueSequence >> difference: aCollection [
	"My elements that aCollection does not include, in a sequence of my species (Pharo's)."
	^ self reject: [ :each | aCollection includes: each ]
]

{ #category : #'set operations' }
ValueSequence >> intersection: aCollection [
	"My elements that aCollection includes, each once, in my order, in a sequence of my species
	(Pharo's, in a defined order)."
	| seen kept |
	seen := Set new.
	kept := OrderedCollection new.
	self do: [ :each |
		((seen includes: each) not and: [ aCollection includes: each ]) ifTrue: [
			seen add: each.
			kept add: each ] ].
	^ self species withAll: kept
]

{ #category : #'set operations' }
ValueSequence >> union: aCollection [
	"My elements and then aCollection's, each once, in a sequence of my species (Pharo's, in a
	defined order)."
	| seen kept |
	seen := Set new.
	kept := OrderedCollection new.
	self do: [ :each | (seen includes: each) ifFalse: [ seen add: each. kept add: each ] ].
	aCollection do: [ :each | (seen includes: each) ifFalse: [ seen add: each. kept add: each ] ].
	^ self species withAll: kept
]

{ #category : #copying }
ValueSequence >> reverse [
	"ANSI's name for reversed."
	^ self reversed
]

{ #category : #copying }
ValueSequence >> first: n [
	"My first n elements, a sequence of my species; an Error when I hold fewer (Pharo's and
	VisualWorks')."
	^ self copyFrom: 1 to: n
]

{ #category : #copying }
ValueSequence >> last: n [
	"My last n elements, a sequence of my species; an Error when I hold fewer."
	^ self copyFrom: self size - n + 1 to: self size
]

{ #category : #copying }
ValueSequence >> allButFirst: n [
	"My elements but the first n, none when I hold n or fewer (Pharo's)."
	^ self copyFrom: n + 1 to: self size
]

{ #category : #copying }
ValueSequence >> allButLast: n [
	"My elements but the last n, none when I hold n or fewer (Pharo's)."
	^ self copyFrom: 1 to: self size - n
]

{ #category : #copying }
ValueSequence >> copyUpTo: anElement [
	"My elements before the first one = anElement, all of them when there is none."
	^ self copyFrom: 1 to: (self indexOf: anElement ifAbsent: [ self size + 1 ]) - 1
]

{ #category : #copying }
ValueSequence >> copyAfter: anElement [
	"My elements after the first one = anElement, none when there is none (Pharo's)."
	^ self copyFrom: (self indexOf: anElement ifAbsent: [ self size ]) + 1 to: self size
]

{ #category : #copying }
ValueSequence >> copyUpToLast: anElement [
	"My elements before the last one = anElement, all of them when there is none (Pharo's)."
	| index |
	index := self findLast: [ :each | each = anElement ].
	^ self copyFrom: 1 to: (index = 0 ifTrue: [ self size ] ifFalse: [ index - 1 ])
]

{ #category : #copying }
ValueSequence >> copyAfterLast: anElement [
	"My elements after the last one = anElement, none when there is none (Pharo's)."
	| index |
	index := self findLast: [ :each | each = anElement ].
	^ self copyFrom: (index = 0 ifTrue: [ self size + 1 ] ifFalse: [ index + 1 ]) to: self size
]

{ #category : #copying }
ValueSequence >> copyWithout: oldElement [
	"My elements but those = oldElement, a sequence of my species (ANSI)."
	^ self reject: [ :each | each = oldElement ]
]

{ #category : #copying }
ValueSequence >> copyReplaceAll: oldSubCollection with: newSubCollection [
	"A sequence of my species in which every occurrence of oldSubCollection's elements, found from
	the left without overlapping, is replaced by newSubCollection's (ANSI); my elements again for
	an empty oldSubCollection."
	| result var start var index |
	result := OrderedCollection new: self size.
	start := 1.
	oldSubCollection isEmpty ifFalse: [
		[ (index := self indexOfSubCollection: oldSubCollection startingAt: start) > 0 ] whileTrue: [
			start to: index - 1 do: [ :i | result addLast: (self at: i) ].
			result addAll: newSubCollection.
			start := index + oldSubCollection size ] ].
	start to: self size do: [ :i | result addLast: (self at: i) ].
	^ self species withAll: result
]

{ #category : #copying }
ValueSequence >> copyReplaceFrom: start to: stop with: replacementCollection [
	"A sequence of my species in which my elements from start to stop are replaced by
	replacementCollection's; stop = start - 1 inserts them before start (ANSI).
	SubscriptOutOfBounds unless start is from 1 to my size + 1 and stop from start - 1 to my
	size."
	| result |
	(start between: 1 and: self size + 1) ifFalse: [ ^ SubscriptOutOfBounds signalFor: start ].
	(stop between: start - 1 and: self size) ifFalse: [ ^ SubscriptOutOfBounds signalFor: stop ].
	result := OrderedCollection new: self size + replacementCollection size.
	1 to: start - 1 do: [ :i | result addLast: (self at: i) ].
	result addAll: replacementCollection.
	stop + 1 to: self size do: [ :i | result addLast: (self at: i) ].
	^ self species withAll: result
]

{ #category : #copying }
ValueSequence >> copyReplaceFrom: start to: stop withObject: replacementElement [
	"A sequence of my species in which each of my elements from start to stop is replaced by
	replacementElement (ANSI); the bounds as copyReplaceFrom:to:with:'s."
	| result |
	(start between: 1 and: self size + 1) ifFalse: [ ^ SubscriptOutOfBounds signalFor: start ].
	(stop between: start - 1 and: self size) ifFalse: [ ^ SubscriptOutOfBounds signalFor: stop ].
	result := OrderedCollection new: self size.
	1 to: self size do: [ :i |
		result addLast: ((i between: start and: stop) ifTrue: [ replacementElement ] ifFalse: [ self at: i ]) ].
	^ self species withAll: result
]

{ #category : #copying }
ValueSequence >> copyReplacing: targetElement withObject: replacementElement [
	"A sequence of my species in which every element = targetElement is replaced by
	replacementElement (ANSI)."
	^ self species withAll: (self collectInto: [ :each |
		each = targetElement ifTrue: [ replacementElement ] ifFalse: [ each ] ])
]

{ #category : #copying }
ValueSequence >> copyReplacing: targetElement with: replacementElement [
	"Pharo's name for copyReplacing:withObject:."
	^ self copyReplacing: targetElement withObject: replacementElement
]

{ #category : #private }
ValueSequence >> collectInto: aBlock [
	"An Array of aBlock's values for my elements, whatever my species."
	| result |
	result := Array new: self size.
	1 to: self size do: [ :index | result at: index put: (aBlock value: (self at: index)) ].
	^ result
]

{ #category : #sorting }
ValueSequence >> sorted: sortBlock [
	"A sequence of my species holding my elements ordered by the two-argument sortBlock (true
	when its first argument may precede its second): Array's stable merge sort ('hello' sorted is
	'ehllo', an Interval's an Array)."
	^ self species withAll: (self asArray sorted: sortBlock)
]

{ #category : #sorting }
ValueSequence >> sorted [
	"A sequence of my species holding my elements in ascending order of <=."
	^ self sorted: [ :a :b | a <= b ]
]

{ #category : #converting }
ValueSequence >> asBag [
	^ Bag withAll: self
]

{ #category : #converting }
ValueSequence >> asByteArray [
	"A ByteArray of my elements, which are Integers from 0 to 255; String answers its UTF-8
	encoding."
	^ ByteArray withAll: self
]

{ #category : #converting }
ValueSequence >> asSortedCollection [
	"A SortedCollection of my elements in ascending order of <=."
	^ SortedCollection withAll: self
]

{ #category : #converting }
ValueSequence >> asSortedCollection: aSortBlock [
	"A SortedCollection of my elements ordered by aSortBlock."
	^ (SortedCollection sortBlock: aSortBlock) addAll: self; yourself
]

{ #category : #converting }
ValueSequence >> asDictionary [
	"A Dictionary of my elements, which are Associations (Pharo's)."
	| result |
	result := Dictionary new.
	self do: [ :each | result add: each ].
	^ result
]

{ #category : #hashing }
ValueSequence >> rehash [
	"Nothing to do (ANSI's rehash): a value's hash is definitive (spec §1.7.5)."
	^ self
]
