"A projected description that leaves a second and a third abort boundary (ADR-016 §3 and its amendment of
2026-12-26; spec §19.5, §19.11.7). The description that a closed child's boundary has made belongs to the
transaction around it and ends with that. The next boundary makes another one of the same object, which says the
same: the projection, the class name, the marks and every field.

shapeOf: writes a description out, with everything below it, so that two of them can be compared."
Class {
	#name : #ProjectionAtFurtherBoundariesTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixtures }
ProjectionAtFurtherBoundariesTest class >> leave: aNumber by: aBlock [
	"The value of aBlock, which signals, for a transaction with aNumber - 1 closed children in one another."
	^ aNumber = 1
		ifTrue: [ Transaction atomic: aBlock ]
		ifFalse: [ Transaction atomic: [ self leaveChildren: aNumber - 1 by: aBlock ] ]
]

{ #category : #fixtures }
ProjectionAtFurtherBoundariesTest class >> leaveChildren: aNumber by: aBlock [
	^ aNumber = 1
		ifTrue: [ Transaction atomicNested: aBlock ]
		ifFalse: [ Transaction atomicNested: [ self leaveChildren: aNumber - 1 by: aBlock ] ]
]

{ #category : #fixtures }
ProjectionAtFurtherBoundariesTest class >> reportOf: aBlock beyond: aNumber [
	"What a handler outside gets of the object that aBlock answers, evaluated in the innermost scope."
	^ [ self leave: aNumber by: [ (ProjectionFailureFixture report: aBlock value) signal ] ]
		on: ProjectionFailureFixture
		do: [ :e | e return: e report ]
]

{ #category : #fixtures }
ProjectionAtFurtherBoundariesTest class >> shapeOf: anObject [
	(anObject isKindOf: ProjectedDescription) ifTrue: [
		^ String streamContents: [ :stream |
			stream nextPutAll: anObject className asString; print: anObject marks.
			anObject truncationReason ifNotNil: [ :reason | stream nextPutAll: reason asString ].
			anObject projection ifNotNil: [
				stream nextPutAll: '('.
				1 to: anObject fieldNames size do: [ :index |
					stream nextPutAll: (anObject fieldNames at: index) asString; nextPutAll: ': '.
					stream nextPutAll: (self shapeOf: (anObject fieldValues at: index)); nextPutAll: '. ' ].
				stream nextPutAll: ')' ] ] ].
	(anObject isKindOf: Association) ifTrue: [ ^ (self shapeOf: anObject key) , '->' , (self shapeOf: anObject value) ].
	anObject isArray ifTrue: [ ^ '{' , (anObject inject: '' into: [ :text :each | text , (self shapeOf: each) , '. ' ]) , '}' ].
	^ anObject printString
]

{ #category : #fixtures }
ProjectionAtFurtherBoundariesTest class >> graph [
	"An object for every projection that the kernel builds in, and for the tests'. The special report's class inherits
	its projection, a node points back at its parent, and an opaque object has none."
	| node special |
	node := ProjectionNodeFixture chainOf: 3.
	special := ProjectionSpecialReportFixture source: 'special' errors: #(1 2) tree: nil.
	^ ProjectionReportFixture
		source: 'x := 1 +'
		errors: {
			OrderedCollection with: 'text' with: node.
			Set with: #one.
			Dictionary new at: #plain put: 1; at: #node put: node; yourself.
			Dictionary new at: node put: 2; yourself.
			StringBuilder new nextPutAll: 'built'; yourself.
			ByteBuffer new: 3.
			ReadStream on: { 1. node }.
			special.
			ProjectionOpaqueFixture holding: 3.
			ProjectionSequenceFixture items: { 1. node } asReadOnlyCopy.
			1/3. $a. 3.5. nil. true. #(1 #(2)). 'key' -> 'value' }
		tree: node
]

{ #category : #tests }
ProjectionAtFurtherBoundariesTest >> testADescriptionSaysTheSameBeyondEveryBoundary [
	| first |
	first := ProjectionAtFurtherBoundariesTest shapeOf: (ProjectionAtFurtherBoundariesTest
		reportOf: [ ProjectionAtFurtherBoundariesTest graph ] beyond: 1).
	#('ProjectionReportFixture' 'ProjectionSpecialReportFixture' '#inherited' '#cycle' '#noProjection' 'associations: '
		'contents: ' 'collection: ' 'elements: ' '(1/3)') do: [ :part |
			self assert: (first includesSubstring: part) description: part ].
	#(2 3 4) do: [ :boundaries |
		self assert: first equals: (ProjectionAtFurtherBoundariesTest shapeOf: (ProjectionAtFurtherBoundariesTest
			reportOf: [ ProjectionAtFurtherBoundariesTest graph ] beyond: boundaries)) ]
]

{ #category : #tests }
ProjectionAtFurtherBoundariesTest >> testAProjectedReportOfAFailedInvocationLeavesTheTransaction [
	"The common case: an invocation of a collection in a transaction fails with a report. Its description is among the
	causes of what leaves the transaction, by one boundary more or two."
	| fail outside |
	outside := ProjectionAtFurtherBoundariesTest shapeOf: (ProjectionAtFurtherBoundariesTest
		reportOf: [ ProjectionAtFurtherBoundariesTest graph ] beyond: 1).
	fail := [ #(1) parallelCollect: [ :each |
		(ProjectionFailureFixture report: ProjectionAtFurtherBoundariesTest graph) signal ] ].
	#(1 2) do: [ :boundaries |
		| failure |
		failure := [ ProjectionAtFurtherBoundariesTest leave: boundaries by: fail ]
			on: TransactionFailure
			do: [ :e | e return: e description ].
		self assert: 1 equals: failure causes size.
		self
			assert: outside
			equals: (ProjectionAtFurtherBoundariesTest shapeOf: (failure causes first fieldAt: #report ifAbsent: [ nil ])) ]
]

{ #category : #tests }
ProjectionAtFurtherBoundariesTest >> testAReferenceThatDoesNotSurviveTheSecondBoundaryIsDescribed [
	"§19.4: 'A parent allocation may survive a child abort but not a later parent abort'. What lay outside both scopes
	keeps its identity through both, what the outer one has allocated keeps it once and is described then."
	| before inChild fail |
	before := OrderedCollection with: 1.
	self assert: ((ProjectionAtFurtherBoundariesTest
		reportOf: [ ProjectionKeepingFixture kept: before made: nil ] beyond: 2) fieldAt: #kept) == before.
	inChild := [ :inner :handler |
		[ Transaction atomicNested: [ (ProjectionFailureFixture report: (ProjectionKeepingFixture kept: inner made: inner)) signal ] ]
			on: ProjectionFailureFixture
			do: handler ].
	self assert: (Transaction atomic: [ | inner |
		inner := OrderedCollection with: 7.
		inChild value: inner value: [ :e | e return: (e report fieldAt: #kept) == inner ] ]).
	fail := [ Transaction atomic: [ inChild value: (OrderedCollection with: 7) value: [ :e | e signal ] ] ].
	self
		assert: 'ProjectionKeepingFixture#()(kept: OrderedCollection#()(size: 1. elements: {7. }. ). made: OrderedCollection#()(size: 1. elements: {7. }. ). )'
		equals: (ProjectionAtFurtherBoundariesTest shapeOf: (fail on: ProjectionFailureFixture do: [ :e | e return: e report ]))
]

{ #category : #tests }
ProjectionAtFurtherBoundariesTest >> testTheLimitsOfAProjectionAreMetOnce [
	"What a limit has cut is cut once: a description at its limit is not shortened again, and says why it was."
	{ [ ProjectionNodeBudgetFixture items: (1 to: 10) asOrderedCollection ].
		[ ProjectionBoundedFixture text: 'a text that is too long' items: #(1 2 3 4 5) asOrderedCollection next: nil ].
		[ ProjectionReportFixture source: 'deep' errors: nil tree: (ProjectionNodeFixture chainOf: 40) ] } do: [ :make | | first |
			first := ProjectionAtFurtherBoundariesTest shapeOf: (ProjectionAtFurtherBoundariesTest reportOf: make beyond: 1).
			self assert: (first includesSubstring: '#truncated').
			#(2 3) do: [ :boundaries |
				self assert: first = (ProjectionAtFurtherBoundariesTest shapeOf: (ProjectionAtFurtherBoundariesTest reportOf: make beyond: boundaries)) ] ]
]

{ #category : #fixtures }
ProjectionAtFurtherBoundariesTest class >> shapeOfHolderKeeping: aBlock making: another placed: aSymbol [
	"What a handler outside reads of a holder with limits. The object that it keeps is what aBlock answers, made in the
	scope that fails, #inside; in the one around it, #outside; or in the one around that, #further. A reference that is
	kept is described at the first boundary that its object does not survive."
	| fail |
	fail := [ :kept | (ProjectionFailureFixture report: (ProjectionBoundedKeepingFixture kept: kept made: another value)) signal ].
	^ self shapeOf: ([
		aSymbol == #inside ifTrue: [ Transaction atomic: [ fail value: aBlock value ] ].
		aSymbol == #outside ifTrue: [ Transaction atomic: [ | kept |
			kept := aBlock value.
			Transaction atomicNested: [ fail value: kept ] ] ].
		Transaction atomic: [ | kept |
			kept := aBlock value.
			Transaction atomicNested: [ Transaction atomicNested: [ fail value: kept ] ] ] ]
				on: ProjectionFailureFixture
				do: [ :e | e return: e report ])
]

{ #category : #tests }
ProjectionAtFurtherBoundariesTest >> testTheLimitsOfTheHolderHoldForWhatIsDescribedLater [
	"The limits of a projection narrow the caps for the subtree that it describes. An object that the holder kept at the
	first boundary belongs to that subtree when a later one describes it: the report is the one of a holder and an object
	that were made in the same scope."
	{ [ (1 to: 100) asOrderedCollection ] -> '#sequenceLength'.
		[ ProjectionNodeFixture chainOf: 9 ] -> '#depth'.
		[ StringBuilder new nextPutAll: (String new: 500 withAll: $x); yourself ] -> '#bytes'.
		[ Dictionary newFrom: { 1 -> 6. 2 -> 7. 3 -> 8. 4 -> 9. 5 -> 10 } ] -> '#nodes' } do: [ :row | | inside |
			inside := ProjectionAtFurtherBoundariesTest shapeOfHolderKeeping: row key making: [ nil ] placed: #inside.
			self assert: (inside includesSubstring: '#truncated') description: inside.
			self assert: (inside includesSubstring: (row value copyFrom: 2 to: row value size)) description: inside.
			#(#outside #further) do: [ :place |
				self
					assert: inside
					equals: (ProjectionAtFurtherBoundariesTest shapeOfHolderKeeping: row key making: [ nil ] placed: place) ] ]
]

{ #category : #tests }
ProjectionAtFurtherBoundariesTest >> testWhatIsDescribedLaterComesInTheOrderOfTheFields [
	"The report is that of a first description of the same graph. The holder has twelve nodes. At the first boundary the
	reference that it keeps takes one of them, and the collection behind it fits. When the object behind the reference is
	described, it comes first, and the collection is cut, with its mark."
	| kept made whole |
	kept := [ OrderedCollection with: 1 with: 2 with: 3 ].
	made := [ (4 to: 8) asOrderedCollection ].
	whole := Transaction atomic: [ | object |
		object := kept value.
		[ Transaction atomicNested: [ (ProjectionFailureFixture report: (ProjectionBoundedKeepingFixture kept: object made: made value)) signal ] ]
			on: ProjectionFailureFixture
			do: [ :e | e return: (ProjectionAtFurtherBoundariesTest shapeOf: (e report fieldAt: #made)) ] ].
	self assert: 'OrderedCollection#()(size: 5. elements: {4. 5. 6. 7. 8. }. )' equals: whole.
	#(#inside #outside #further) do: [ :place |
		self
			assert: 'ProjectionBoundedKeepingFixture#()(kept: OrderedCollection#()(size: 3. elements: {1. 2. 3. }. ). made: OrderedCollection#(#truncated)nodes(size: 5. elements: {4. 5. 6. 7. }. ). )'
			equals: (ProjectionAtFurtherBoundariesTest shapeOfHolderKeeping: kept making: made placed: place) ]
]

{ #category : #tests }
ProjectionAtFurtherBoundariesTest >> testTheLimitsOfAHolderEndWithIt [
	"What stands behind a holder with limits, in the same list, is told whole, by every boundary."
	#(1 2 3) do: [ :count | | shape |
		shape := ProjectionAtFurtherBoundariesTest shapeOf: (ProjectionAtFurtherBoundariesTest
			reportOf: [ ProjectionKeepingFixture kept: nil made: {
				ProjectionBoundedKeepingFixture kept: nil made: 1.
				(1 to: 30) asOrderedCollection } ]
			beyond: count).
		self assert: (shape includesSubstring: '#truncated') not description: shape.
		self assert: (shape includesSubstring: ' 29. 30. }') description: shape ]
]

{ #category : #tests }
ProjectionAtFurtherBoundariesTest >> testTheDepthCountsFromTheHolder [
	"Also where the holder lies deeper in the second report than in the first: a handler in the outer scope puts what it
	got into a report of its own."
	| alone within |
	alone := ProjectionAtFurtherBoundariesTest
		shapeOfHolderKeeping: [ ProjectionNodeFixture chainOf: 9 ] making: [ nil ] placed: #inside.
	within := [ Transaction atomic: [ | kept |
		kept := ProjectionNodeFixture chainOf: 9.
		[ Transaction atomicNested: [ (ProjectionFailureFixture report: (ProjectionBoundedKeepingFixture kept: kept made: nil)) signal ] ]
			on: ProjectionFailureFixture
			do: [ :e | (ProjectionFailureFixture report: (ProjectionReportFixture source: nil errors: { { e report } } tree: nil)) signal ] ] ]
				on: ProjectionFailureFixture
				do: [ :e | e return: e report ].
	self
		assert: 'ProjectionReportFixture#()(source: nil. errors: Array#()(size: 1. elements: {Array#()(size: 1. elements: {' , alone , '. }. ). }. ). tree: nil. )'
		equals: (ProjectionAtFurtherBoundariesTest shapeOf: within)
]

{ #category : #tests }
ProjectionAtFurtherBoundariesTest >> testACircleOfAnOuterScopeIsToldOneRoundMore [
	"An object of the outer scope that keeps itself. The first boundary describes it and keeps the reference, which
	survives there. The next one follows it, and meets the object on its path only then. No further round comes later."
	#(2 3) do: [ :count | | report |
		report := [ Transaction atomic: [ | object |
			object := ProjectionKeepingFixture new.
			object setKept: object made: 5.
			ProjectionAtFurtherBoundariesTest leaveChildren: count - 1 by: [ (ProjectionFailureFixture report: object) signal ] ] ]
				on: ProjectionFailureFixture
				do: [ :e | e return: e report ].
		self
			assert: 'ProjectionKeepingFixture#()(kept: ProjectionKeepingFixture#()(kept: ProjectionKeepingFixture#(#cycle). made: 5. ). made: 5. )'
			equals: (ProjectionAtFurtherBoundariesTest shapeOf: report) ]
]

{ #category : #tests }
ProjectionAtFurtherBoundariesTest >> testWhatAProgramHasPutIntoADescriptionStays [
	"A program can fill an object of the class. One without a projection that holds something else, and no reference, is a
	value like any other, and crosses every boundary as itself."
	#(1 2 3) do: [ :count | | report made |
		report := ProjectionAtFurtherBoundariesTest
			reportOf: [ | own |
				own := ProjectedDescription basicNew.
				own
					instVarNamed: 'className' put: #Own;
					instVarNamed: 'marks' put: 0;
					instVarNamed: 'fieldNames' put: #name;
					instVarNamed: 'fieldValues' put: 5;
					complete.
				ProjectionKeepingFixture kept: nil made: own ]
			beyond: count.
		made := report fieldAt: #made.
		self assert: #(#Own #name 5) asArray equals: { made className. made fieldNames. made fieldValues } ]
]

{ #category : #fixtures }
ProjectionAtFurtherBoundariesTest class >> hasRoomForAPayloadAtItsLimit [
	"Whether the heap may grow to 128 MiB. A payload may have sixteen megabytes, and a test at that limit holds the
	originals, the copies of a boundary and those of the next one. Under a ceiling of 48 MiB, at which
	scripts/check.sh runs the whole suite (ADR-032 E.11.8), there is no room for it."
	| heap |
	heap := RuntimeDiagnostics heap.
	"The ceiling in words, or the fixed heap."
	^ ((heap at: 1) ifNil: [ heap at: 2 ]) * 8 >= (128 * 1024 * 1024)
]

{ #category : #tests }
ProjectionAtFurtherBoundariesTest >> testAPayloadAtItsLimitIsNotCutAgain [
	"The 65,536 nodes and the sixteen megabytes of the whole payload count a description that is made again as they
	counted the first. A collection near the end and the third block have been cut."
	ProjectionAtFurtherBoundariesTest hasRoomForAPayloadAtItsLimit ifFalse: [ ^ self skip: 'needs a heap of 128 MiB' ].
	{ [ ((1 to: 80) collect: [ :each | (1 to: 1024) asOrderedCollection ]) asOrderedCollection ].
		[ { ByteBuffer new: 6000000. ByteBuffer new: 6000001. ByteBuffer new: 6000002. 7 } ] } do: [ :make | | sizes first |
			sizes := [ :boundaries | | report |
				report := (ProjectionAtFurtherBoundariesTest
					reportOf: [ ProjectionKeepingFixture kept: nil made: make value ] beyond: boundaries) fieldAt: #made.
				(report fieldAt: #elements) asArray collect: [ :each |
					(each isKindOf: ProjectedDescription)
						ifTrue: [ { each truncationReason. (each fieldAt: #elements ifAbsent: [ each fieldAt: #contents ifAbsent: [ #() ] ]) size } ]
						ifFalse: [ each ] ] ].
			first := (sizes value: 1) printString.
			self assert: ((first includesSubstring: '#nodes') or: [ first includesSubstring: '#bytes' ]) description: first.
			#(2 3) do: [ :boundaries | self assert: first equals: (sizes value: boundaries) printString ] ]
]

{ #category : #tests }
ProjectionAtFurtherBoundariesTest >> testTheReportsOfTwoInvocationsShareOnePayload [
	"§19.8, §1.4: the descriptions made again are one payload of sixteen megabytes. Equal contents in two of them count once;
	of two that differ and do not fit together the second is cut, marked, and still names its class."
	| leave |
	ProjectionAtFurtherBoundariesTest hasRoomForAPayloadAtItsLimit ifFalse: [ ^ self skip: 'needs a heap of 128 MiB' ].
	leave := [ :sizes |
		[ Transaction atomic: [
			(ChildFailureExportTest
				aggregateOf: (sizes collect: [ :each |
					[ #(1) parallelCollect: [ :i |
						(ProjectionFailureFixture report: (ProjectionKeepingFixture kept: nil made: (ByteArray new: each))) signal ] ]
							on: CollectionFailure
							do: [ :e | e return: e failures first ] ])
				omitting: 0) signal ] ]
			on: TransactionFailure
			do: [ :e | e return: (e description causes collect: [ :each | each fieldAt: #report ifAbsent: [ nil ] ]) ] ].
	{ #(9000000 9000000) -> #(9000000 9000000). #(9000000 9000001) -> #(9000000 nil) } do: [ :row | | reports |
		reports := leave value: row key.
		self
			assert: #(#ProjectionKeepingFixture #ProjectionKeepingFixture) asArray
			equals: (reports collect: [ :each | each className ]) asArray.
		reports with: row value do: [ :report :size | | made |
			made := report fieldAt: #made.
			size isNil
				ifTrue: [
					self assert: #ByteArray equals: made className.
					self assert: #bytes equals: made truncationReason ]
				ifFalse: [ self assert: size equals: made size ] ] ]
]

{ #category : #fixtures }
ProjectionAtFurtherBoundariesTest class >> answersOfShortagesBeyond: aNumber [
	"What a handler outside gets, #whole or #minimal, as one allocation of the report after the other fails; or the shape
	of anything else. The last answer is that without a shortage. nil without the build for it."
	| report whole answers var nth var more |
	report := [ self shapeOf: (self reportOf: [ self graph ] beyond: aNumber) ].
	whole := report value.
	answers := OrderedCollection new.
	nth := 1.
	more := true.
	[ more ] whileTrue: [ | var answer |
		answer := nil.
		more := RuntimeFaultInjection failAt: #duringFailureEncoding class: #reporting operation: #failureEncode nth: nth during: [
			answer := report on: TransactionFailure do: [ :e | e return: #minimal ] ].
		more == #notAvailable ifTrue: [ ^ nil ].
		answers add: (answer = whole ifTrue: [ #whole ] ifFalse: [ answer ]).
		nth := nth + 1 ].
	^ answers
]

{ #category : #tests }
ProjectionAtFurtherBoundariesTest >> testAShortageAtTheSecondBoundary [
	"§27.6.4: whichever allocation of the report fails, the handler outside gets the whole report or a minimal failure, and
	nothing in between. The next transaction commits. The second boundary makes the report again, so that it allocates
	about as much as the first."
	| one two |
	one := ProjectionAtFurtherBoundariesTest answersOfShortagesBeyond: 1.
	one isNil ifTrue: [ ^ self skip: 'needs feature fault-injection' ].
	two := ProjectionAtFurtherBoundariesTest answersOfShortagesBeyond: 2.
	{ one. two } do: [ :answers |
		self assert: #whole equals: answers last.
		self assert: (answers allButLast allSatisfy: [ :each | each == #minimal ]) description: answers asSet printString ].
	self assert: two size > (one size * 3 // 2) description: { one size. two size } printString.
	self assert: 3 equals: (Transaction atomic: [ 3 ])
]
