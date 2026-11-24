"The inspectors' and the baseline's primitives (ADR-021 D.3, E.1, E.4 h; spec §2.1, §2.5, §29.1,
§31; slice WS-A11.1). IdentityObject >> objectId observes ADR-001's lazy numeric ID: reserved when
first observed, the same ever after and across a collection, and only an identity object has one —
a value answers doesNotUnderstand:, having no allocation identity (§2.1); the save and restore leg
is a Rust test (crates/manytalk/tests/object_id.rs), since only manytalk build saves an image.
RuntimeDiagnostics ownerOf: names an object's owning domain as one of a fixed vocabulary of Symbols
with the owner's pid or the actor's reference hash, never a tag, an address or a worker (§31).
RuntimeDiagnostics collections counts every collection with the pauses, the live words and the
roots of the last one, and RuntimeDiagnostics tagBudget the subdivision tags issued and retired, the
credits held, the remainder and, since slice WS-A12.3, the retired tags a full collection's census
returned to the budget (ADR-018 G.3; ADR-022 J row 5): a census may raise the remainder by what it
returned, so the tests bound the remainder by the tags reissued meanwhile. Since slice WS-RC2
(ADR-034 B.4) RuntimeDiagnostics collectGarbageCompacting runs a collection as collectGarbage
does, compacting under every setting but never, and RuntimeDiagnostics compactions reports the
compactions in ten fields, the setting among them; collections keeps its five. Since slice
WS-E10.2 (the System reporter) RuntimeDiagnostics heap reports the heap now in ten fields and seed
the scheduler's seed, and the collector's two settings change at run time: copyThreads: and
compactionSetting: answer what they replaced, the heap and compactions report the setting in force,
a refusal is InvalidArgument before any change, and each test sets back what it changed, the start's
copy-thread count bringing the start's V0 back."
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
InspectorPrimitivesTest >> testCopyThreadsReportTheCountThePlacementAndTheObserver [
	"ADR-032 D.3 to D.5 (slice WS-R1P.4): copyThreads' eleven fields — the knee at least one, V0 a
	count, the placement one of three, the count-up's time and its reason both present or both
	nil, its steps { threads. words. nanos } from two threads up (D95: V0 first), the last
	collection copied by no more threads than it was offered and offered no more than the knee,
	and no mismatch while the observer has no factor. Under the reference executor with a Level 0 form every copy is at one
	thread and no count-up runs, but under --gc-compact always, where compactions take the
	session's count (ADR-034 A.8, question 7; slice WS-E10.2's review, n10)."
	| record steps |
	RuntimeDiagnostics collectGarbage.
	record := RuntimeDiagnostics copyThreads.
	self assert: 11 equals: record size.
	self assert: (record at: 1) isInteger.
	self assert: (record at: 1) >= 1.
	self assert: (record at: 2) isInteger.
	self assert: (record at: 2) >= 0.
	self assert: (#(#compact #spread #none) includes: (record at: 3)).
	self assert: (record at: 4) isNil equals: (record at: 5) isNil.
	steps := record at: 6.
	self assert: steps isArray.
	steps isEmpty ifFalse: [ self assert: 2 equals: (steps first at: 1) ].
	steps do: [ :step |
		self assert: 3 equals: step size.
		self assert: (step at: 1) >= 1.
		self assert: (step at: 2) > 0.
		self assert: (step at: 3) >= 0 ].
	self assert: (record at: 7) >= 1.
	self assert: (record at: 7) <= (record at: 8).
	self assert: (record at: 8) <= (record at: 1).
	self assert: (record at: 9) >= 0.
	self assert: ((record at: 10) isNil or: [ (record at: 10) isInteger ]).
	self assert: false equals: (record at: 11).
	((RuntimeDiagnostics workers at: 1) = #reference
		and: [ RuntimeDiagnostics levelZeroMode ~= #disabled
		and: [ (RuntimeDiagnostics compactions at: 8) ~= #always ] ]) ifTrue: [
			self assert: 1 equals: (record at: 1).
			self assert: (record at: 4) isNil.
			self assert: 1 equals: (record at: 7) ]
]

{ #category : #tests }
InspectorPrimitivesTest >> testCollectGarbageCompactingCompactsAndCompactionsReportIt [
	"ADR-034 B.4 (slice WS-RC2): collectGarbageCompacting runs a collection led here and answers
	the collection count, as collectGarbage does; compactions answers ten fields, the setting one of
	the three (slice WS-RC2d retired the measuring setting budget, D116). Under every setting but
	never the collection compacted: the count of compactions grew, its pauses are Floats of
	milliseconds, the longest no less than the last, the live words set, the words moved and the
	dense prefix no more than them, at least one thread. Under never it copied and the count
	stayed. Collections stays five fields, counting both methods."
	| before count after |
	before := RuntimeDiagnostics compactions.
	self assert: 10 equals: before size.
	count := RuntimeDiagnostics collectGarbageCompacting.
	self assert: count isInteger.
	self assert: count >= 1.
	after := RuntimeDiagnostics compactions.
	self assert: 10 equals: after size.
	self assert: (#(#never #auto #always) includes: (after at: 8)).
	(after at: 8) = #never
		ifTrue: [ self assert: (before at: 1) equals: (after at: 1) ]
		ifFalse: [
			self assert: (after at: 1) >= ((before at: 1) + 1).
			self assert: (after at: 2) isFloat.
			self assert: (after at: 3) isFloat.
			self assert: (after at: 2) <= (after at: 3).
			self assert: (after at: 4) > 0.
			self assert: (after at: 5) <= (after at: 4).
			self assert: (after at: 6) <= (after at: 4).
			self assert: (after at: 7) >= 1 ].
	self assert: (after at: 9) isInteger.
	self assert: (after at: 9) >= 0.
	self assert: (after at: 10) isInteger.
	self assert: (after at: 10) >= 0.
	self assert: 5 equals: RuntimeDiagnostics collections size.
	self assert: (RuntimeDiagnostics collections at: 1) >= count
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
	"E.4 (h): { issued. retired. credits. remaining. reissued }, Integers, the retired tags among
	the issued; a fresh region issues a subdivision tag and takes it from the remainder, which a
	full collection's census meanwhile may raise by the tags it returned (ADR-022 J row 5)."
	| before after |
	before := RuntimeDiagnostics tagBudget.
	self assert: 5 equals: before size.
	before do: [ :each | self assert: each isInteger. self assert: each >= 0 ].
	self assert: (before at: 2) <= (before at: 1).
	self assert: (before at: 4) > 0.
	OwnedRegion create.
	after := RuntimeDiagnostics tagBudget.
	self assert: (after at: 1) >= ((before at: 1) + 1).
	self assert: (after at: 4) <= ((before at: 4) - 1 + ((after at: 5) - (before at: 5))).
	self assert: (after at: 2) <= (after at: 1).
	self assert: (after at: 5) >= (before at: 5)
]

{ #category : #tests }
InspectorPrimitivesTest >> testTagBudgetIssuesOneTagPerAllocatingCallback [
	"E.4 (h) and (f): every callback of a parallel collection that allocates takes one tag, its
	default allocation lease's fresh subdivision — taken from its worker's batch of reserved
	records since slice WS-A11.5 —, so issued grows by the callbacks exactly, a reissued tag
	counted as any other, and the credits the collection secured are all spent or handed back;
	remaining grows by no more than a census returned meanwhile (a batch's unused tags are
	reserved, available to nothing else; ADR-022 J row 5)."
	| before after results |
	before := RuntimeDiagnostics tagBudget.
	results := (1 to: 40) parallelCollect: [ :i | (Array with: i) first ].
	after := RuntimeDiagnostics tagBudget.
	self assert: (results inject: 0 into: [ :a :b | a + b ]) equals: 820.
	self assert: (after at: 1) - (before at: 1) equals: 40.
	self assert: (after at: 3) equals: (before at: 3).
	self assert: (after at: 4) <= ((before at: 4) + ((after at: 5) - (before at: 5))).
	self assert: (after at: 2) <= (after at: 1)
]

{ #category : #tests }
InspectorPrimitivesTest >> testTagBudgetReissuesRetiredTagsAfterAFullCollection [
	"ADR-022 J row 5 (slice WS-A12.3): a full collection's census returns to the budget the retired
	tags no live object carries, and reissued counts them. Rounds of allocating callbacks whose
	objects are dropped at once — their fresh subdivisions retire with their retirement batches,
	which run once a few hundred forgotten processes are pending — and a forced collection after
	each, until reissued moves: it never falls, and remaining grows by no more than it returned.
	A tag a live object carries stays out of reach: the callbacks' results are SmallIntegers."
	| before var after var rounds |
	before := RuntimeDiagnostics tagBudget.
	after := before.
	rounds := 0.
	[ (after at: 5) = (before at: 5) and: [ rounds < 12 ] ] whileTrue: [
		| results |
		rounds := rounds + 1.
		results := (1 to: 300) parallelCollect: [ :i | (Array with: i) first ].
		self assert: (results inject: 0 into: [ :a :b | a + b ]) equals: 45150.
		RuntimeDiagnostics collectGarbage.
		after := RuntimeDiagnostics tagBudget ].
	self assert: (after at: 5) > (before at: 5).
	self assert: (after at: 1) - (before at: 1) equals: rounds * 300.
	self assert: (after at: 3) equals: (before at: 3).
	self assert: (after at: 4) <= ((before at: 4) + ((after at: 5) - (before at: 5))).
	self assert: (after at: 2) <= (after at: 1)
]

{ #category : #tests }
InspectorPrimitivesTest >> testHeapReportsTheCeilingTheThresholdTheTouchedWordsAndTheSettingsInForce [
	"Slice WS-E10.2 (ADR-032 C.3, E.8, B, D.4; ADR-034 B.2; section 29.1, 31): heap's ten fields —
	the ceiling or the fixed heap, at most one of them set; the threshold, the carved and the
	touched words, the touched at least the carved; the last pause a Float of milliseconds; the
	session's wall time; the copy threads in force (0 only in the oracle's builds) and V0 in force;
	auto's switch a Boolean; the most copy threads a run-time setting takes —, and seed an Integer."
	| record |
	RuntimeDiagnostics collectGarbage.
	record := RuntimeDiagnostics heap.
	self assert: 11 equals: record size.
	self assert: ((record at: 1) isNil or: [ (record at: 1) isInteger and: [ (record at: 1) > 0 ] ]).
	self assert: ((record at: 2) isNil or: [ (record at: 2) isInteger and: [ (record at: 2) > 0 ] ]).
	self assert: ((record at: 1) isNil or: [ (record at: 2) isNil ]).
	self assert: (record at: 3) isInteger.
	self assert: (record at: 3) > 0.
	self assert: (record at: 4) > 0.
	self assert: (record at: 5) >= (record at: 4).
	self assert: (record at: 6) isFloat.
	self assert: (record at: 6) >= 0.
	self assert: (record at: 7) isInteger.
	self assert: (record at: 7) >= 0.
	self assert: (record at: 8) isInteger.
	self assert: (record at: 8) >= 0.
	self assert: (record at: 9) isInteger.
	self assert: (record at: 9) >= 0.
	self assert: ((record at: 10) == true or: [ (record at: 10) == false ]).
	self assert: ((record at: 11) between: 1 and: 4096).
	self assert: RuntimeDiagnostics seed isInteger
]

{ #category : #tests }
InspectorPrimitivesTest >> testTheCollectorSettingsChangeAtRunTimeAndRefuseBeforeAnyChange [
	"Slice WS-E10.2 (ADR-032 B, D.4 and ADR-034 B.1 as amended; section 31): the copy threads set
	to two — three where the session started with two — answer the count they replaced, heap
	reports it in force with V0's rule off, and the next collection is offered it at most; the
	start's count set back brings the start's V0 back.
	Under the reference executor with a Level 0 form the set is refused, the count staying one. The
	compaction setting set to always answers the one it replaced, compactions reports always, and a
	requested collection compacts; the setting is set back. Anything but an Integer from 1 to 4096,
	or one of the three Symbols, is InvalidArgument, before any change. A session started under
	never, or in the oracle's builds, leaves the setting or the count unchanged. Its allocation and
	its collections thus depend on the run's own settings, by design: the release gate's aligned
	comparison against the oracle leaves it out (slice WS-K26)."
	| start inForce setting count most |
	self should: [ RuntimeDiagnostics copyThreads: 0 ] raise: InvalidArgument.
	self should: [ RuntimeDiagnostics copyThreads: 'two' ] raise: InvalidArgument.
	self should: [ RuntimeDiagnostics compactionSetting: #sometimes ] raise: InvalidArgument.
	self should: [ RuntimeDiagnostics compactionSetting: 'always' ] raise: InvalidArgument.
	start := RuntimeDiagnostics copyThreads at: 1.
	count := start = 2 ifTrue: [ 3 ] ifFalse: [ 2 ].
	inForce := RuntimeDiagnostics heap at: 8.
	most := RuntimeDiagnostics heap at: 11.
	(most < 4096 and: [ most + 1 ~= start ]) ifTrue: [
		self should: [ RuntimeDiagnostics copyThreads: most + 1 ] raise: InvalidArgument.
		self assert: inForce equals: (RuntimeDiagnostics heap at: 8) ].
	((RuntimeDiagnostics workers at: 1) = #reference and: [ RuntimeDiagnostics levelZeroMode ~= #disabled ])
		ifTrue: [
			self should: [ RuntimeDiagnostics copyThreads: 2 ] raise: InvalidArgument.
			self assert: inForce equals: (RuntimeDiagnostics heap at: 8) ]
		ifFalse: [
			(inForce > 0 and: [ count <= most ]) ifTrue: [
				[	self assert: inForce equals: (RuntimeDiagnostics copyThreads: count).
					self assert: count equals: (RuntimeDiagnostics heap at: 8).
					self assert: 0 equals: (RuntimeDiagnostics heap at: 9).
					RuntimeDiagnostics collectGarbage.
					self assert: (RuntimeDiagnostics copyThreads at: 8) <= count ]
						ensure: [ RuntimeDiagnostics copyThreads: start ].
				self assert: start equals: (RuntimeDiagnostics heap at: 8).
				self assert: (RuntimeDiagnostics copyThreads at: 2) equals: (RuntimeDiagnostics heap at: 9) ] ].
	setting := RuntimeDiagnostics compactions at: 8.
	setting = #never ifFalse: [
		[	| count reforms |
			self assert: setting equals: (RuntimeDiagnostics compactionSetting: #always).
			self assert: #always equals: (RuntimeDiagnostics compactions at: 8).
			count := RuntimeDiagnostics compactions at: 1.
			reforms := RuntimeDiagnostics frozenCode at: 7.
			RuntimeDiagnostics collectGarbage.
			"A re-form of the frozen code region copies in the compaction's place: the test
			builds' MANYTALK_FROZEN_REFORM may make this collection one (ADR-033 H.9)."
			self assert: ((RuntimeDiagnostics compactions at: 1) > count
				or: [ (RuntimeDiagnostics frozenCode at: 7) > reforms ]) ]
				ensure: [ RuntimeDiagnostics compactionSetting: setting ] ].
	self assert: setting equals: (RuntimeDiagnostics compactions at: 8)
]
