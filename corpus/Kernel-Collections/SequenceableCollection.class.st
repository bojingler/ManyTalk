"I am the abstract superclass of the identity collections whose elements are ordered and
addressed by an Integer index from 1 to size: at:, at:put: and size are the subclass's
responsibility, everything else is derived. Two sequenceable collections of the same class are
= when their elements are pairwise =; this is additional identity-branch equality (spec §1.1)
and does not change allocation identity. Since slice WS-L1c (the library audit's L1c table) the
ANSI and everyday sequence protocol is here — at:ifAbsent:, after:, before:, findFirst:,
findLast:, indexOfSubCollection:startingAt:(ifAbsent:), from:to:do:, from:to:keysAndValuesDo:,
withIndexCollect:, pairsDo:, reverse, first:, last:, allButFirst:, allButLast:, copyUpTo: and its
three kin, copyWithout:, the four copyReplace… forms (results of my species, built by
speciesWithAll:), atAll:put:, atAllPut:, replaceFrom:to:with:, replaceFrom:to:withObject: —, and
ValueSequence repeats the reading part of it."
Class {
	#name : #SequenceableCollection,
	#superclass : #Collection,
	#category : 'Kernel-Collections'
}

{ #category : #accessing }
SequenceableCollection >> at: index [
	self subclassResponsibility
]

{ #category : #accessing }
SequenceableCollection >> at: index put: anObject [
	self subclassResponsibility
]

{ #category : #accessing }
SequenceableCollection >> first [
	^ self at: 1
]

{ #category : #accessing }
SequenceableCollection >> last [
	^ self at: self size
]

{ #category : #accessing }
SequenceableCollection >> allButFirst [
	^ self copyFrom: 2 to: self size
]

{ #category : #accessing }
SequenceableCollection >> allButLast [
	^ self copyFrom: 1 to: self size - 1
]

{ #category : #accessing }
SequenceableCollection >> indexOf: anObject [
	^ self indexOf: anObject ifAbsent: [ 0 ]
]

{ #category : #accessing }
SequenceableCollection >> indexOf: anObject ifAbsent: aBlock [
	1 to: self size do: [ :index | (self at: index) = anObject ifTrue: [ ^ index ] ].
	^ aBlock value
]

{ #category : #comparing }
SequenceableCollection >> = aCollection [
	self class == aCollection class ifFalse: [ ^ false ].
	self size = aCollection size ifFalse: [ ^ false ].
	1 to: self size do: [ :index | (self at: index) = (aCollection at: index) ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #comparing }
SequenceableCollection >> hash [
	| var hash |
	hash := self class name hash.
	1 to: (self size min: 8) do: [ :index | hash := (hash bitXor: (self at: index) hash) * 31 bitAnd: 16r3FFFFFFF ].
	^ hash
]

{ #category : #enumerating }
SequenceableCollection >> do: aBlock [
	1 to: self size do: [ :index | aBlock value: (self at: index) ]
]

{ #category : #enumerating }
SequenceableCollection >> doWithIndex: aBlock [
	1 to: self size do: [ :index | aBlock value: (self at: index) value: index ]
]

{ #category : #enumerating }
SequenceableCollection >> withIndexDo: aBlock [
	^ self doWithIndex: aBlock
]

{ #category : #enumerating }
SequenceableCollection >> keysAndValuesDo: aBlock [
	1 to: self size do: [ :index | aBlock value: index value: (self at: index) ]
]

{ #category : #enumerating }
SequenceableCollection >> reverseDo: aBlock [
	self size to: 1 by: -1 do: [ :index | aBlock value: (self at: index) ]
]

{ #category : #enumerating }
SequenceableCollection >> collect: aBlock [
	| result |
	result := self species new: self size.
	1 to: self size do: [ :index | result at: index put: (aBlock value: (self at: index)) ].
	^ result
]

{ #category : #enumerating }
SequenceableCollection >> select: aBlock [
	| selected |
	selected := OrderedCollection new.
	self do: [ :each | (aBlock value: each) ifTrue: [ selected add: each ] ].
	^ self species withAll: selected
]

{ #category : #enumerating }
SequenceableCollection >> with: aCollection collect: aBlock [
	"aBlock's values for my elements and aCollection's at the same index, as collect: answers them
	(so an OrderedCollection answers one too, and a SortedCollection an OrderedCollection)."
	| var index |
	self size = aCollection size ifFalse: [ ^ self error: 'collections must have the same size' ].
	index := 0.
	^ self collect: [ :each | aBlock value: each value: (aCollection at: (index := index + 1)) ]
]

{ #category : #enumerating }
SequenceableCollection >> with: aCollection do: aBlock [
	self size = aCollection size ifFalse: [ ^ self error: 'collections must have the same size' ].
	1 to: self size do: [ :index | aBlock value: (self at: index) value: (aCollection at: index) ]
]

{ #category : #testing }
SequenceableCollection >> includes: anObject [
	^ (self indexOf: anObject) > 0
]

{ #category : #testing }
SequenceableCollection >> isSequenceable [
	^ true
]

{ #category : #copying }
SequenceableCollection >> copyFrom: start to: stop [
	"A collection of my species with my elements from start to stop, none when stop < start.
	SubscriptOutOfBounds for the first index of that range that I do not have (ANSI), before the
	copy is allocated: a wrong index can ask for more slots than an object can have."
	| result |
	(self firstMissingFrom: start to: stop) ifNotNil: [ :index | ^ SubscriptOutOfBounds signalFor: index ].
	result := self species new: (stop - start + 1 max: 0).
	result replaceFrom: 1 to: result size with: self startingAt: start.
	^ result
]

{ #category : #private }
SequenceableCollection >> firstMissingFrom: start to: stop [
	"The first index from start to stop that I do not have, nil when I have them all or there is
	none. Nil for a bound that is no Integer too: it is refused where it is used."
	(start isInteger and: [ stop isInteger ]) ifFalse: [ ^ nil ].
	stop < start ifTrue: [ ^ nil ].
	(start between: 1 and: self size) ifFalse: [ ^ start ].
	^ stop > self size ifTrue: [ self size + 1 ] ifFalse: [ nil ]
]

{ #category : #copying }
SequenceableCollection >> , aCollection [
	| result |
	result := self species new: self size + aCollection size.
	result replaceFrom: 1 to: self size with: self startingAt: 1.
	result replaceFrom: self size + 1 to: result size with: aCollection startingAt: 1.
	^ result
]

{ #category : #copying }
SequenceableCollection >> copyWith: anObject [
	^ self , (Array with: anObject)
]

{ #category : #copying }
SequenceableCollection >> reversed [
	| result size |
	size := self size.
	result := self species new: size.
	1 to: size do: [ :index | result at: index put: (self at: size + 1 - index) ].
	^ result
]

{ #category : #copying }
SequenceableCollection >> replaceFrom: start to: stop with: replacement startingAt: replacementStart [
	| offset |
	offset := replacementStart - start.
	start to: stop do: [ :index | self at: index put: (replacement at: index + offset) ]
]

{ #category : #accessing }
SequenceableCollection >> swap: firstIndex with: secondIndex [
	| temp |
	temp := self at: firstIndex.
	self at: firstIndex put: (self at: secondIndex).
	self at: secondIndex put: temp
]

{ #category : #sorting }
SequenceableCollection >> sorted: sortBlock [
	"A new Array of my elements ordered by the two-argument sortBlock (true when its first
	argument may precede its second): a stable top-down merge sort over copies, so the
	receiver is never modified and a read-only literal sorts like any other sequence."
	| size half |
	size := self size.
	size <= 1 ifTrue: [ ^ Array withAll: self ].
	half := size // 2.
	^ self
		mergeSorted: ((self copyFrom: 1 to: half) sorted: sortBlock)
		with: ((self copyFrom: half + 1 to: size) sorted: sortBlock)
		using: sortBlock
]

{ #category : #private }
SequenceableCollection >> mergeSorted: left with: right using: sortBlock [
	"The stable merge of the two sorted Arrays left and right into a new Array: an element of
	left precedes an element of right unless sortBlock says the right one may not follow it."
	| result var i var j |
	result := Array new: left size + right size.
	i := 1.
	j := 1.
	1 to: result size do: [ :k |
		(j > right size or: [ i <= left size and: [ sortBlock value: (left at: i) value: (right at: j) ] ])
			ifTrue: [
				result at: k put: (left at: i).
				i := i + 1 ]
			ifFalse: [
				result at: k put: (right at: j).
				j := j + 1 ] ].
	^ result
]

{ #category : #converting }
SequenceableCollection >> readStream [
	^ ReadStream on: self
]

{ #category : #'random numbers' }
SequenceableCollection >> atRandom [
	"An element drawn from the current process's default generator (Random class >> default;
	Pharo's); an error for an empty collection."
	^ self atRandom: Random default
]

{ #category : #'random numbers' }
SequenceableCollection >> atRandom: aRandom [
	"An element drawn from aRandom."
	self isEmpty ifTrue: [ ^ self error: 'atRandom of an empty collection' ].
	^ self at: (aRandom nextInt: self size)
]

{ #category : #'random numbers' }
SequenceableCollection >> shuffled [
	"A copy with the elements in an order drawn from the current process's default generator
	(Pharo's)."
	^ self shuffledBy: Random default
]

{ #category : #'random numbers' }
SequenceableCollection >> shuffledBy: aRandom [
	"A copy with the elements in an order drawn from aRandom: Durstenfeld's Fisher-Yates shuffle,
	from the last index down to 2, each swapped with one drawn from 1 to it. A read-only receiver,
	a literal array, is its own copy: its elements are shuffled in a writable copyFrom:to:."
	| copy |
	copy := self isReadOnly ifTrue: [ self copyFrom: 1 to: self size ] ifFalse: [ self copy ].
	copy size to: 2 by: -1 do: [ :index | copy swap: index with: (aRandom nextInt: index) ].
	^ copy
]

{ #category : #accessing }
SequenceableCollection >> at: index ifAbsent: exceptionBlock [
	"The element at index, or the value of exceptionBlock when index is not from 1 to my size
	(ANSI)."
	^ (index between: 1 and: self size)
		ifTrue: [ self at: index ]
		ifFalse: [ exceptionBlock value ]
]

{ #category : #accessing }
SequenceableCollection >> after: target [
	"The element after the first one = target (ANSI); an Error when target is absent or last."
	| index |
	index := self indexOf: target.
	index = 0 ifTrue: [ ^ self error: 'Object is not in the collection' ].
	index = self size ifTrue: [ ^ self error: 'no element after the last' ].
	^ self at: index + 1
]

{ #category : #accessing }
SequenceableCollection >> before: target [
	"The element before the first one = target (ANSI); an Error when target is absent or first."
	| index |
	index := self indexOf: target.
	index = 0 ifTrue: [ ^ self error: 'Object is not in the collection' ].
	index = 1 ifTrue: [ ^ self error: 'no element before the first' ].
	^ self at: index - 1
]

{ #category : #accessing }
SequenceableCollection >> findFirst: aBlock [
	"The index of the first element for which aBlock answers true, 0 when there is none (ANSI)."
	1 to: self size do: [ :index | (aBlock value: (self at: index)) ifTrue: [ ^ index ] ].
	^ 0
]

{ #category : #accessing }
SequenceableCollection >> findLast: aBlock [
	"The index of the last element for which aBlock answers true, 0 when there is none (ANSI)."
	self size to: 1 by: -1 do: [ :index | (aBlock value: (self at: index)) ifTrue: [ ^ index ] ].
	^ 0
]

{ #category : #accessing }
SequenceableCollection >> indexOfSubCollection: aSubCollection startingAt: anIndex [
	"The index of the first occurrence of aSubCollection's elements among mine, at anIndex or
	later, compared by =; 0 when there is none (ANSI)."
	^ self indexOfSubCollection: aSubCollection startingAt: anIndex ifAbsent: [ 0 ]
]

{ #category : #accessing }
SequenceableCollection >> indexOfSubCollection: aSubCollection startingAt: anIndex ifAbsent: exceptionBlock [
	"The index of the first occurrence of aSubCollection's elements among mine, at anIndex or
	later, compared by =, anIndex itself for an empty aSubCollection; else the value of
	exceptionBlock (ANSI)."
	anIndex to: self size - aSubCollection size + 1 do: [ :start |
		(self hasSubCollection: aSubCollection at: start) ifTrue: [ ^ start ] ].
	^ exceptionBlock value
]

{ #category : #private }
SequenceableCollection >> hasSubCollection: aSubCollection at: start [
	"Whether aSubCollection's elements are mine from start on; the caller keeps them within me."
	1 to: aSubCollection size do: [ :offset |
		(self at: start + offset - 1) = (aSubCollection at: offset) ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #enumerating }
SequenceableCollection >> from: start to: stop do: aBlock [
	"aBlock with each of my elements from index start to stop (ANSI)."
	start to: stop do: [ :index | aBlock value: (self at: index) ]
]

{ #category : #enumerating }
SequenceableCollection >> from: start to: stop keysAndValuesDo: aBlock [
	"aBlock with each index from start to stop and my element there (ANSI)."
	start to: stop do: [ :index | aBlock value: index value: (self at: index) ]
]

{ #category : #enumerating }
SequenceableCollection >> withIndexCollect: aBlock [
	"aBlock's values for each element and its index, as collect: answers them (Pharo's)."
	| var index |
	index := 0.
	^ self collect: [ :each | aBlock value: each value: (index := index + 1) ]
]

{ #category : #enumerating }
SequenceableCollection >> collectWithIndex: aBlock [
	"Pharo's other name for withIndexCollect:."
	^ self withIndexCollect: aBlock
]

{ #category : #enumerating }
SequenceableCollection >> pairsDo: aBlock [
	"aBlock with my first and second elements, then the third and fourth, and so on; an odd last
	element is left out (Pharo's)."
	1 to: self size // 2 do: [ :pair | aBlock value: (self at: pair * 2 - 1) value: (self at: pair * 2) ]
]

{ #category : #copying }
SequenceableCollection >> reverse [
	"ANSI's name for reversed."
	^ self reversed
]

{ #category : #copying }
SequenceableCollection >> first: n [
	"My first n elements, as copyFrom:to: answers them; an Error when I hold fewer (Pharo's and
	VisualWorks')."
	^ self copyFrom: 1 to: n
]

{ #category : #copying }
SequenceableCollection >> last: n [
	"My last n elements, as copyFrom:to: answers them; an Error when I hold fewer."
	^ self copyFrom: self size - n + 1 to: self size
]

{ #category : #copying }
SequenceableCollection >> allButFirst: n [
	"My elements but the first n, none when I hold n or fewer (Pharo's)."
	^ self copyFrom: n + 1 to: self size
]

{ #category : #copying }
SequenceableCollection >> allButLast: n [
	"My elements but the last n, none when I hold n or fewer (Pharo's)."
	^ self copyFrom: 1 to: self size - n
]

{ #category : #copying }
SequenceableCollection >> copyUpTo: anElement [
	"My elements before the first one = anElement, all of them when there is none."
	^ self copyFrom: 1 to: (self indexOf: anElement ifAbsent: [ self size + 1 ]) - 1
]

{ #category : #copying }
SequenceableCollection >> copyAfter: anElement [
	"My elements after the first one = anElement, none when there is none (Pharo's)."
	^ self copyFrom: (self indexOf: anElement ifAbsent: [ self size ]) + 1 to: self size
]

{ #category : #copying }
SequenceableCollection >> copyUpToLast: anElement [
	"My elements before the last one = anElement, all of them when there is none (Pharo's)."
	| index |
	index := self findLast: [ :each | each = anElement ].
	^ self copyFrom: 1 to: (index = 0 ifTrue: [ self size ] ifFalse: [ index - 1 ])
]

{ #category : #copying }
SequenceableCollection >> copyAfterLast: anElement [
	"My elements after the last one = anElement, none when there is none (Pharo's)."
	| index |
	index := self findLast: [ :each | each = anElement ].
	^ self copyFrom: (index = 0 ifTrue: [ self size + 1 ] ifFalse: [ index + 1 ]) to: self size
]

{ #category : #copying }
SequenceableCollection >> copyWithout: oldElement [
	"My elements but those = oldElement, as reject: answers them (ANSI)."
	^ self reject: [ :each | each = oldElement ]
]

{ #category : #copying }
SequenceableCollection >> copyReplaceAll: oldSubCollection with: newSubCollection [
	"A copy, of my species, in which every occurrence of oldSubCollection's elements, found from
	the left without overlapping, is replaced by newSubCollection's (ANSI); an equal copy for an
	empty oldSubCollection."
	| result var start var index |
	result := OrderedCollection new: self size.
	start := 1.
	oldSubCollection isEmpty ifFalse: [
		[ (index := self indexOfSubCollection: oldSubCollection startingAt: start) > 0 ] whileTrue: [
			start to: index - 1 do: [ :i | result addLast: (self at: i) ].
			result addAll: newSubCollection.
			start := index + oldSubCollection size ] ].
	start to: self size do: [ :i | result addLast: (self at: i) ].
	^ self speciesWithAll: result
]

{ #category : #copying }
SequenceableCollection >> copyReplaceFrom: start to: stop with: replacementCollection [
	"A copy, of my species, in which my elements from start to stop are replaced by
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
	^ self speciesWithAll: result
]

{ #category : #copying }
SequenceableCollection >> copyReplaceFrom: start to: stop withObject: replacementElement [
	"A copy, of my species, in which each of my elements from start to stop is replaced by
	replacementElement (ANSI); the bounds as copyReplaceFrom:to:with:'s."
	| result |
	(start between: 1 and: self size + 1) ifFalse: [ ^ SubscriptOutOfBounds signalFor: start ].
	(stop between: start - 1 and: self size) ifFalse: [ ^ SubscriptOutOfBounds signalFor: stop ].
	result := OrderedCollection new: self size.
	1 to: self size do: [ :i |
		result addLast: ((i between: start and: stop) ifTrue: [ replacementElement ] ifFalse: [ self at: i ]) ].
	^ self speciesWithAll: result
]

{ #category : #copying }
SequenceableCollection >> copyReplacing: targetElement withObject: replacementElement [
	"A copy, of my species, in which every element = targetElement is replaced by
	replacementElement (ANSI)."
	| result |
	result := OrderedCollection new: self size.
	self do: [ :each | result addLast: (each = targetElement ifTrue: [ replacementElement ] ifFalse: [ each ]) ].
	^ self speciesWithAll: result
]

{ #category : #copying }
SequenceableCollection >> copyReplacing: targetElement with: replacementElement [
	"Pharo's name for copyReplacing:withObject:."
	^ self copyReplacing: targetElement withObject: replacementElement
]

{ #category : #replacing }
SequenceableCollection >> atAll: indexCollection put: anObject [
	"Store anObject at each index of indexCollection (ANSI)."
	indexCollection do: [ :index | self at: index put: anObject ]
]

{ #category : #replacing }
SequenceableCollection >> atAllPut: anObject [
	"Store anObject at every index (ANSI)."
	1 to: self size do: [ :index | self at: index put: anObject ]
]

{ #category : #replacing }
SequenceableCollection >> replaceFrom: start to: stop with: replacementElements [
	"Store replacementElements' elements at start to stop, as many as the range holds (ANSI);
	InvalidArgument when their number differs."
	stop - start + 1 = replacementElements size ifFalse: [
		^ InvalidArgument signal: 'the replacement must have as many elements as the range' ].
	self replaceFrom: start to: stop with: replacementElements startingAt: 1
]

{ #category : #replacing }
SequenceableCollection >> replaceFrom: start to: stop withObject: replacementElement [
	"Store replacementElement at every index from start to stop (ANSI)."
	start to: stop do: [ :index | self at: index put: replacementElement ]
]
