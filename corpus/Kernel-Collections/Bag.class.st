"I am an unordered collection that counts my elements: an element may occur several times, and
occurrencesOf: answers how often (ANSI's <Bag> and <Bag factory>). Elements are distinct by = and
hash, as in a Set, and nil cannot be one; equal elements are occurrences of the one first added,
which do: supplies (1 and then 1.0 are two occurrences of 1). add:withOccurrences: adds several occurrences at once,
remove:ifAbsent: removes one; do: supplies each element as often as it occurs, the occurrences
of one element one after another, the elements in no particular order; collect: answers a Bag
(ANSI), as select: and reject: do. Two of us are equal when we have one class and each element occurs
as often in the one as in the other (Pharo's); one that changes while it is a key or an element of
another collection is not found there any more, as for a Set.

I am an owned identity collection (D168; slice WS-L1c), whose counts live in a Dictionary from
each distinct element to its number of occurrences, so that add:, remove: and occurrencesOf:
take constant time and my size is kept, not counted. Every update is a store into my own
storage: inside a transaction it is the attempt's, rolled back when the attempt aborts (§17.4)."
Class {
	#name : #Bag,
	#superclass : #Collection,
	#instVars : [ 'counts', 'tally' ],
	#category : 'Kernel-Collections'
}

{ #category : #'instance creation' }
Bag class >> new [
	"An empty Bag (ANSI)."
	^ self new: 8
]

{ #category : #'instance creation' }
Bag class >> new: capacity [
	"An empty Bag with room for capacity distinct elements before it grows (ANSI)."
	^ self basicNew setCounts: (Dictionary new: capacity)
]

{ #category : #initialization }
Bag >> setCounts: aDictionary [
	counts := aDictionary.
	tally := 0
]

{ #category : #accessing }
Bag >> size [
	"The number of occurrences of all my elements."
	^ tally
]

{ #category : #adding }
Bag >> add: newObject [
	"Add one occurrence of newObject; answer newObject (ANSI). nil is no element: an Error, as
	for a Set."
	^ self add: newObject withOccurrences: 1
]

{ #category : #adding }
Bag >> add: newObject withOccurrences: anInteger [
	"Add anInteger occurrences of newObject, a positive Integer of them; answer newObject (ANSI).
	nil is no element: an Error, as for a Set; InvalidArgument for any other count."
	newObject isNil ifTrue: [ ^ self error: 'nil cannot be an element of a Bag' ].
	(anInteger isInteger and: [ anInteger > 0 ]) ifFalse: [
		^ InvalidArgument signal: 'the occurrences must be a positive Integer' ].
	counts
		at: (counts storedKeyFor: newObject ifAbsent: [ newObject ])
		put: (counts at: newObject ifAbsent: [ 0 ]) + anInteger.
	tally := tally + anInteger.
	^ newObject
]

{ #category : #removing }
Bag >> remove: oldObject ifAbsent: exceptionBlock [
	"Remove one occurrence of oldObject and answer it, or the value of exceptionBlock when it does
	not occur (ANSI)."
	| count |
	count := self occurrencesOf: oldObject.
	count = 0 ifTrue: [ ^ exceptionBlock value ].
	count = 1
		ifTrue: [ counts removeKey: oldObject ]
		ifFalse: [ counts at: (counts storedKeyFor: oldObject ifAbsent: [ oldObject ]) put: count - 1 ].
	tally := tally - 1.
	^ oldObject
]

{ #category : #testing }
Bag >> occurrencesOf: anObject [
	"How many times anObject occurs in me (ANSI), looked up by its hash."
	anObject isNil ifTrue: [ ^ 0 ].
	^ counts at: anObject ifAbsent: [ 0 ]
]

{ #category : #comparing }
Bag >> = aBag [
	"Same class, and every element as often, in whatever order (Pharo's). The sizes are compared
	first; where they are equal and aBag has each of mine as often as I, it has nothing else."
	self == aBag ifTrue: [ ^ true ].
	self class == aBag class ifFalse: [ ^ false ].
	tally = aBag size ifFalse: [ ^ false ].
	counts keysAndValuesDo: [ :each :count | (aBag occurrencesOf: each) = count ifFalse: [ ^ false ] ].
	^ true
]

{ #category : #comparing }
Bag >> hash [
	"One that no order changes, of every element and how often it occurs, the elements hashed as my
	counts place them."
	| var hash |
	hash := tally.
	counts keysAndValuesDo: [ :each :count | hash := hash bitXor: (counts hashOf: each) + count ].
	^ hash bitAnd: 16r3FFFFFFF
]

{ #category : #testing }
Bag >> includes: anObject [
	^ (self occurrencesOf: anObject) > 0
]

{ #category : #enumerating }
Bag >> do: aBlock [
	"aBlock with each element as often as it occurs, the occurrences of one element one after
	another. An immutable read of the receiver."
	counts keysAndValuesDo: [ :each :count | count timesRepeat: [ aBlock value: each ] ]
]

{ #category : #converting }
Bag >> asBag [
	^ self
]

{ #category : #hashing }
Bag >> rehash [
	counts rehash
]

{ #category : #copying }
Bag >> postCopy [
	counts := counts copy
]

{ #category : #copying }
Bag >> deepCopyInto: copies [
	"A Bag recorded in copies before my elements are visited, holding the deep copy of each element
	with its count, added afresh (D174 (3), D180): a copied element hashes as itself. Each element
	is asked of copies with its count (DeepCopies >> copyOfMember:occurrences:of:, where a class
	extension may defer it). The counts are kept in a new dictionary of my counts' own class
	(species), an IdentityDictionary for a subclass that counts by identity; a subclass's own named
	slots are copied as slots (deepCopyNamedSlotsAfter:in:)."
	| copy |
	copy := self shallowCopy.
	copies at: self put: copy.
	copy setCounts: (counts species new: (counts size max: 8)).
	copy deepCopyNamedSlotsAfter: Bag in: copies.
	counts keysAndValuesDo: [ :each :count |
		copy add: (copies copyOfMember: each occurrences: count of: copy) withOccurrences: count ].
	^ copy
]
