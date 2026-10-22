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
==).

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
	receiver: nothing is sorted in place (SortedCollection and sort: are compatibility-parcel
	candidates, docs/compatibility-plan.md)."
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
