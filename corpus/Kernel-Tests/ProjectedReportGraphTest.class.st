"A report says the same whether its objects were made in the scope that fails first or in the scopes around it
(ADR-016 §3 and its amendment of 2026-12-26; spec §19.4, §19.8). Random graphs of holders with and without limits of
their own, collections, builders, streams, values, shared objects and circles. The measure is the first description:
the same graph made in one scope and told beyond one boundary.

Two things a later boundary cannot make good. What an earlier one has cut stays cut, and it may have cut where a first
description has room: a value that crosses there with a reference in it counts its own fields. So a graph whose objects
lie in several scopes is compared where no boundary before the last has cut anything. And an object of an outer scope
that leads back to itself is told one round more (ProjectionAtFurtherBoundariesTest), so that only the innermost scope
has circles.
No scope changes an object of another one: that write is rolled back, and the next boundary describes another state."
Class {
	#name : #ProjectedReportGraphTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #graphs }
ProjectedReportGraphTest class >> generator: aSeed [
	"A block that answers a number from 1 to its argument."
	| cell |
	cell := Array with: aSeed * 7919 + 13.
	^ [ :k |
		cell at: 1 put: (cell at: 1) * 1103515245 + 12345 \\ 2147483648.
		((cell at: 1) // 65536 \\ k) + 1 ]
]

{ #category : #graphs }
ProjectedReportGraphTest class >> plan: aSeed limits: aBoolean [
	"{ the number of scopes. for each object { its scope. its kind. what it holds } }. An object holds nil, a number, a
	text as { size. letter }, bytes as { #bytes. size }, or an object as { #object. index }, an older one unless it lies
	in a circle."
	| next scopes count scopeOf kinds |
	next := self generator: aSeed.
	scopes := 1 + (next value: 3).
	count := 2 + (next value: 7).
	scopeOf := (1 to: count) collect: [ :i | i = count ifTrue: [ scopes ] ifFalse: [ next value: scopes ] ].
	kinds := aBoolean
		ifTrue: [ #(#plain #wide #bounded #back #deep #everyBounded) ]
		ifFalse: [ #(#plain #plain #plain #plain #plain #every) ].
	^ { scopes. (1 to: count) collect: [ :i | | kind |
		kind := i = count
			ifTrue: [ kinds at: (next value: 6) ]
			ifFalse: [ (kinds , #(#value #value #list #array #builder #dictionary #stream #copy #copy #association))
				at: (next value: 16) ].
		{ scopeOf at: i. kind. (1 to: (self sizeOf: kind by: next)) collect: [ :k |
			self content: next of: i kind: kind in: scopeOf ] } ] }
]

{ #category : #graphs }
ProjectedReportGraphTest class >> sizeOf: aSymbol by: next [
	(#(#every #everyBounded) includes: aSymbol) ifTrue: [ ^ 8 ].
	(#(#list #array #builder #dictionary #stream #copy) includes: aSymbol) ifTrue: [ ^ next value: 5 ].
	^ 2
]

{ #category : #graphs }
ProjectedReportGraphTest class >> content: next of: anIndex kind: aSymbol in: scopeOf [
	| which last circles from |
	which := next value: 10.
	last := scopeOf size.
	circles := (scopeOf at: anIndex) = (scopeOf at: last)
		and: [ (#(#value #stream #copy #association) includes: aSymbol) not and: [ (next value: 5) = 1 ] ].
	from := (1 to: (circles ifTrue: [ last ] ifFalse: [ anIndex - 1 ]))
		select: [ :each | (scopeOf at: each) <= (scopeOf at: anIndex) ].
	which = 1 ifTrue: [ ^ (next value: 3) = 1 ifTrue: [ { #bytes. next value: 45 } ] ifFalse: [ nil ] ].
	which = 2 ifTrue: [ ^ next value: 99 ].
	(which <= 4 or: [ from isEmpty ]) ifTrue: [ ^ { next value: 45. next value: 26 } ].
	^ { #object. from at: (next value: from size) }
]

{ #category : #graphs }
ProjectedReportGraphTest class >> contentsOf: aSpec in: objects [
	^ (aSpec at: 3) collect: [ :each | each isArray ifTrue: [ self content: each in: objects ] ifFalse: [ each ] ]
]

{ #category : #graphs }
ProjectedReportGraphTest class >> content: anArray in: objects [
	(anArray at: 1) = #object ifTrue: [ ^ objects at: (anArray at: 2) ].
	(anArray at: 1) = #bytes ifTrue: [ ^ ByteArray new: (anArray at: 2) ].
	^ String new: (anArray at: 1) withAll: (Character value: 96 + (anArray at: 2))
]

{ #category : #graphs }
ProjectedReportGraphTest class >> make: aSpec in: objects [
	"The object of aSpec. What cannot change later has what it holds, the others get it afterwards."
	| kind size contents |
	kind := aSpec at: 2.
	size := (aSpec at: 3) size.
	kind == #plain ifTrue: [ ^ ProjectionKeepingFixture new ].
	kind == #wide ifTrue: [ ^ ProjectionWideKeepingFixture new ].
	kind == #bounded ifTrue: [ ^ ProjectionBoundedKeepingFixture new ].
	kind == #back ifTrue: [ ^ ProjectionBackKeepingFixture new ].
	kind == #deep ifTrue: [ ^ ProjectionDeepKeepingFixture new ].
	kind == #every ifTrue: [ ^ ProjectionEveryKindFixture new ].
	kind == #everyBounded ifTrue: [ ^ ProjectionEveryKindBoundedFixture new ].
	kind == #list ifTrue: [ ^ OrderedCollection new ].
	kind == #array ifTrue: [ ^ Array new: size ].
	kind == #dictionary ifTrue: [ ^ Dictionary new ].
	kind == #builder ifTrue: [
		^ StringBuilder new nextPutAll: (String new: size * 13 withAll: (Character value: 64 + size)); yourself ].
	contents := self contentsOf: aSpec in: objects.
	kind == #stream ifTrue: [ ^ ReadStream on: contents ].
	kind == #copy ifTrue: [ ^ contents asReadOnlyCopy ].
	kind == #association ifTrue: [ ^ (contents at: 1) -> (contents at: 2) ].
	^ ProjectionKeepingValueFixture kept: (contents at: 1) made: (contents at: 2)
]

{ #category : #graphs }
ProjectedReportGraphTest class >> fill: anObject by: aSpec in: objects [
	| kind contents |
	kind := aSpec at: 2.
	(#(#value #stream #builder #copy #association) includes: kind) ifTrue: [ ^ self ].
	contents := self contentsOf: aSpec in: objects.
	kind == #list ifTrue: [ ^ contents do: [ :each | anObject add: each ] ].
	(#(#every #everyBounded) includes: kind) ifTrue: [ ^ anObject setAll: contents ].
	(#(#array #dictionary) includes: kind) ifTrue: [
		^ 1 to: contents size do: [ :i | anObject at: i put: (contents at: i) ] ].
	anObject setKept: (contents at: 1) made: (contents at: 2)
]

{ #category : #graphs }
ProjectedReportGraphTest class >> tell: specs at: scopeOf from: aScope to: last in: objects handled: outer [
	"Makes the objects of aScope and enters the next, or fails with the last object. The scope outer handles the failure
	and answers what it reads of the report."
	1 to: specs size do: [ :i |
		(scopeOf at: i) = aScope ifTrue: [ objects at: i put: (self make: (specs at: i) in: objects) ] ].
	1 to: specs size do: [ :i |
		(scopeOf at: i) = aScope ifTrue: [ self fill: (objects at: i) by: (specs at: i) in: objects ] ].
	aScope = last ifTrue: [ (ProjectionFailureFixture report: (objects at: specs size)) signal ].
	^ self within: aScope = outer do: [
		Transaction atomicNested: [
			self tell: specs at: scopeOf from: aScope + 1 to: last in: objects handled: outer ] ]
]

{ #category : #graphs }
ProjectedReportGraphTest class >> within: aBoolean do: aBlock [
	^ aBoolean
		ifFalse: aBlock
		ifTrue: [ aBlock
			on: ProjectionFailureFixture
			do: [ :e | e return: (ProjectionAtFurtherBoundariesTest shapeOf: e report) ] ]
]

{ #category : #graphs }
ProjectedReportGraphTest class >> told: specs at: scopeOf last: last handled: outer [
	"What the scope outer reads of the report, or, for 0, the program outside: the object i is made in the scope
	(scopeOf at: i), and the scope last fails."
	^ self within: outer = 0 do: [
		Transaction atomic: [
			self tell: specs at: scopeOf from: 1 to: last in: (Array new: specs size) handled: outer ] ]
]

{ #category : #graphs }
ProjectedReportGraphTest class >> compare: aSeed limits: aBoolean [
	"#same or #differs, against the first description; #cut where an earlier boundary than the last has cut something;
	#cutLast where the last one did, and the report is still the same."
	| plan last specs scopeOf first before spread |
	plan := self plan: aSeed limits: aBoolean.
	last := plan at: 1.
	specs := plan at: 2.
	scopeOf := specs collect: [ :each | each at: 1 ].
	first := self told: specs at: (specs collect: [ :each | 1 ]) last: 1 handled: 0.
	first = (self told: specs at: (specs collect: [ :each | last ]) last: last handled: 0) ifFalse: [ ^ #differs ].
	last = 1 ifTrue: [ ^ #same ].
	before := self told: specs at: scopeOf last: last handled: 1.
	spread := self told: specs at: scopeOf last: last handled: 0.
	(before includesSubstring: '#truncated') ifTrue: [
		^ (spread includesSubstring: '#truncated') ifTrue: [ #cut ] ifFalse: [ #differs ] ].
	first = spread ifFalse: [ ^ #differs ].
	^ (first includesSubstring: '#truncated') ifTrue: [ #cutLast ] ifFalse: [ #same ]
]

{ #category : #graphs }
ProjectedReportGraphTest class >> count: seeds limits: aBoolean [
	"{ the seeds that differ. how many were cut before the last boundary. how many only there }"
	| var differing var cut var cutLast |
	differing := #().
	cut := 0.
	cutLast := 0.
	seeds do: [ :seed | | result |
		result := self compare: seed limits: aBoolean.
		result == #differs ifTrue: [ differing := differing , { seed } ].
		result == #cut ifTrue: [ cut := cut + 1 ].
		result == #cutLast ifTrue: [ cutLast := cutLast + 1 ] ].
	^ { differing. cut. cutLast }
]

{ #category : #tests }
ProjectedReportGraphTest >> testHoldersWithLimits [
	| found |
	found := ProjectedReportGraphTest count: (1 to: 300) limits: true.
	self assert: #() equals: (found at: 1).
	self assert: (found at: 3) > 10 description: 'cut by the last boundary alone: ' , (found at: 3) printString
]

{ #category : #tests }
ProjectedReportGraphTest >> testHoldersWithoutLimits [
	self assert: { #(). 0. 0 } equals: (ProjectedReportGraphTest count: (1 to: 300) limits: false)
]

{ #category : #tests }
ProjectedReportGraphTest >> testEqualDescriptionsOfOneValueAndOfTwo [
	"A value that does not fit the bytes of the holder is told by its class. Three of these descriptions are equal here:
	one of a list's element, and one that stands in both fields of an object, where it counts once. So it does again."
	0 to: 14 do: [ :size | | fail |
		fail := [ | long |
			long := 1 -> (String new: 100 withAll: $l).
			(ProjectionFailureFixture report: (ProjectionWideKeepingFixture
				kept: { long. ProjectionKeepingFixture kept: long made: long. (1 to: size) asOrderedCollection }
				made: nil)) signal ].
		self
			assert: (ProjectedReportGraphTest within: true do: [ Transaction atomic: fail ])
			equals: (ProjectedReportGraphTest within: true do: [ Transaction atomic: [ Transaction atomicNested: fail ] ]) ]
]

{ #category : #tests }
ProjectedReportGraphTest >> testTwoHoldersThatShareAValue [
	"Below a holder with a limit of nodes, two holders at one depth keep the same value, which leads to an object of a
	scope. It counts once where the holders are values, and for each of them where they are objects that a reference can
	come back to. The list behind them gets the nodes that are left, one after the other."
	{ [ :value :i | OrderedCollection with: value with: i ].
		[ :value :i | ProjectionKeepingValueFixture kept: value made: i ] } do: [ :holder | | var cut |
			cut := 0.
			0 to: 10 do: [ :size | | value fail first |
				value := [ | object |
					object := ProjectionOpaqueFixture holding: 9.
					ProjectionKeepingValueFixture kept: nil made: object ].
				fail := [ :shared |
					(ProjectionFailureFixture report: (ProjectionWideKeepingFixture
						kept: { holder value: shared value: 1. holder value: shared value: 2. (1 to: size) asOrderedCollection }
						made: nil)) signal ].
				first := ProjectedReportGraphTest within: true do: [ Transaction atomic: [ fail value: value value ] ].
				(first includesSubstring: '#truncated') ifTrue: [ cut := cut + 1 ].
				self assert: first equals: (ProjectedReportGraphTest within: true do: [
					Transaction atomic: [ Transaction atomicNested: [ fail value: value value ] ] ]).
				self assert: first equals: (ProjectedReportGraphTest within: true do: [
					Transaction atomic: [ | shared |
						shared := value value.
						Transaction atomicNested: [ fail value: shared ] ] ]) ].
			self assert: cut > 0 & (cut < 11) description: cut printString ]
]
