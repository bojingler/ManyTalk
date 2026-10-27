"The inspectors' and the baseline's primitives (ADR-021 D.3, E.1, E.4 h; spec §2.1, §2.5, §29.1,
§31; slice WS-A11.1). IdentityObject >> objectId observes ADR-001's lazy numeric ID: reserved when
first observed, the same ever after and across a collection, and only an identity object has one —
a value answers doesNotUnderstand:, having no allocation identity (§2.1); the save and restore leg
is a Rust test (crates/manytalk/tests/object_id.rs), since only manytalk build saves an image.
RuntimeDiagnostics ownerOf: names an object's owning domain as one of a fixed vocabulary of Symbols
with the owner's pid or the actor's reference hash, never a tag, an address or a worker (§31).
RuntimeDiagnostics collections counts every collection with the pauses, the live words and the
roots of the last one, and RuntimeDiagnostics tagBudget the subdivision tags issued and retired, the
credits held and the remainder (ADR-018 G.3; the census and the reissue are M8's, D37 question 10)."
Class {
	#name : #InspectorPrimitivesTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #tests }
InspectorPrimitivesTest >> testObjectIdIsLazyStableAcrossACollectionAndAnIdentityObjectsOnly [
	"D.3, §2.1, §2.5: the ID is reserved on the first observation and answered unchanged ever
	after, two objects never share one, a collection moves the object but not its ID, a class
	has one as any identity object, and a value has none."
	| first second id |
	first := Array new: 3.
	second := OrderedCollection new.
	id := first objectId.
	self assert: id isInteger.
	self assert: id >= 0.
	self assert: id equals: first objectId.
	self deny: id = second objectId.
	self assert: second objectId equals: second objectId.
	RuntimeDiagnostics collectGarbage.
	self assert: id equals: first objectId.
	self assert: second objectId equals: second objectId.
	self deny: first objectId = second objectId.
	self assert: Array objectId equals: Array objectId.
	self deny: Array objectId = id.
	self should: [ 3 objectId ] raise: MessageNotUnderstood.
	self should: [ #aSymbol objectId ] raise: MessageNotUnderstood.
	self should: [ (1 / 2) objectId ] raise: MessageNotUnderstood.
	self should: [ 'text' objectId ] raise: MessageNotUnderstood
]

{ #category : #tests }
InspectorPrimitivesTest >> testOwnerOfNamesTheDomainNeverATagAnAddressOrAWorker [
	"D.3: { domain. pid. actor. referenceFree } with domain one of a fixed vocabulary — #process
	with this process's pid for its own objects, #value for an immediate or a completed value,
	#runtime for a class, #readOnly for a literal Array, #image for a region-0 binding, #shared for
	a shared region's object — and nothing else in the record."
	| domains mine other shared |
	domains := #(#process #actor #shared #image #value #runtime #readOnly #escrow #discarded #retired).
	mine := RuntimeDiagnostics ownerOf: (Array new: 2).
	self assert: 4 equals: mine size.
	self assert: #process equals: (mine at: 1).
	self assert: (mine at: 2) isInteger.
	self assert: (mine at: 3) isNil.
	self deny: (mine at: 4).
	other := RuntimeDiagnostics ownerOf: OrderedCollection new.
	self assert: (mine at: 2) equals: (other at: 2).
	self assert: (RuntimeDiagnostics processes anySatisfy: [ :row | (row at: 1) = (mine at: 2) ]).
	self assert: { #value. nil. nil. true } equals: (RuntimeDiagnostics ownerOf: 3) asArray.
	self assert: #value equals: ((RuntimeDiagnostics ownerOf: #aSymbol) at: 1).
	self assert: #value equals: ((RuntimeDiagnostics ownerOf: 'text') at: 1).
	self assert: #value equals: ((RuntimeDiagnostics ownerOf: nil) at: 1).
	self assert: #runtime equals: ((RuntimeDiagnostics ownerOf: Array) at: 1).
	self assert: #runtime equals: ((RuntimeDiagnostics ownerOf: Array class) at: 1).
	self assert: #readOnly equals: ((RuntimeDiagnostics ownerOf: #(1 2)) at: 1).
	self assert: #image equals: ((RuntimeDiagnostics ownerOf: (TransactionRegionZeroBindings classVariableBindingAt: #X)) at: 1).
	shared := SharedRegion create.
	self assert: #shared equals: ((RuntimeDiagnostics ownerOf: (shared allocateDuring: [ Array new: 1 ])) at: 1).
	{ mine. other. RuntimeDiagnostics ownerOf: Array. RuntimeDiagnostics ownerOf: #(1 2) } do: [ :record |
		self assert: (domains includes: (record at: 1)).
		self assert: ((record at: 2) isNil or: [ (record at: 2) isInteger ]).
		self assert: ((record at: 3) isNil or: [ (record at: 3) isInteger ]) ]
]

{ #category : #tests }
InspectorPrimitivesTest >> testCollectionsCountsEveryCollectionWithItsPausesLiveWordsAndRoots [
	"E.1: { count. totalMillis. maxMillis. lastLiveWords. lastRootsVisited } — a collection led
	here adds one to the count, the pauses are Floats of milliseconds with the longest no more
	than the total, and the last collection left live words and visited roots."
	| before after |
	before := RuntimeDiagnostics collections.
	self assert: 5 equals: before size.
	RuntimeDiagnostics collectGarbage.
	after := RuntimeDiagnostics collections.
	self assert: (after at: 1) >= ((before at: 1) + 1).
	self assert: (after at: 2) isFloat.
	self assert: (after at: 2) >= (before at: 2).
	self assert: (after at: 3) isFloat.
	self assert: (after at: 3) >= 0.
	self assert: (after at: 3) <= (after at: 2).
	self assert: (after at: 4) isInteger.
	self assert: (after at: 4) > 0.
	self assert: (after at: 5) isInteger.
	self assert: (after at: 5) > 0
]

{ #category : #tests }
InspectorPrimitivesTest >> testTagBudgetCountsIssuedRetiredCreditsAndRemaining [
	"E.4 (h): { issued. retired. credits. remaining }, Integers, the retired tags among the
	issued; a fresh region issues a subdivision tag and takes it from the remainder."
	| before after |
	before := RuntimeDiagnostics tagBudget.
	self assert: 4 equals: before size.
	before do: [ :each | self assert: each isInteger. self assert: each >= 0 ].
	self assert: (before at: 2) <= (before at: 1).
	self assert: (before at: 4) > 0.
	OwnedRegion create.
	after := RuntimeDiagnostics tagBudget.
	self assert: (after at: 1) >= ((before at: 1) + 1).
	self assert: (after at: 4) <= ((before at: 4) - 1).
	self assert: (after at: 2) <= (after at: 1)
]

{ #category : #tests }
InspectorPrimitivesTest >> testTagBudgetIssuesOneTagPerAllocatingCallback [
	"E.4 (h) and (f): every callback of a parallel collection that allocates takes one tag, its
	default allocation lease's fresh subdivision — taken from its worker's batch of reserved
	records since slice WS-A11.5 —, so issued grows by the callbacks exactly and the credits
	the collection secured are all spent or handed back; remaining never grows (a batch's
	unused tags are reserved, available to nothing else)."
	| before after results |
	before := RuntimeDiagnostics tagBudget.
	results := (1 to: 40) parallelCollect: [ :i | (Array with: i) first ].
	after := RuntimeDiagnostics tagBudget.
	self assert: (results inject: 0 into: [ :a :b | a + b ]) equals: 820.
	self assert: (after at: 1) - (before at: 1) equals: 40.
	self assert: (after at: 3) equals: (before at: 3).
	self assert: (after at: 4) <= (before at: 4).
	self assert: (after at: 2) <= (after at: 1)
]
