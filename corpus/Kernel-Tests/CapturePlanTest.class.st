"CapturePlan, the one capture-and-authority plan per operation of ADR-013 (spec §6.8.6, §4.21.11):
the snapshot shorthand (an Array of Symbols answers the plan through asCapturePlan, anything else
is InvalidArgument), value equality over the set of snapshot names, composition with , (names
merged keeping the first occurrence, requests concatenated), the cascade form CapturePlan build:
with its CapturePlanBuilder (used only inside the block), printOn: listing the elements, plans as
inert values (a literal-array plan is deeply shareable, a composed one holds Arrays its creator
owns), and the rule that independent operations and safe callables take snapshot entries only:
a plan with borrow or allocation requests (built with the three-field constructor; the request
values arrive in M4) is InvalidCapture on futureUnder:, futureTransferTo:under:, Task
execute:under:, execute:transferTo:under:, asSafeCallableUnder: and Generator on:under:, before
acceptance — no child, no bound receiver, no ledger record (§4.21.2, §6.8.7, §6.9.3; since slice
WS-K58 the session-wide child count is compared from a baseline read once the ledger holds
still, quiescentLedgerCounts, so the children of earlier tests settling meanwhile do not count).
Since slice WS-B8.1 (ADR-022 J row 3) a literal array of Symbols as an under: argument is the
capture-plan literal its standard form CapturePlan snapshotting: #( ... ) answers, built once and
taken by the façades as it is (testALiteralPlanIsBuiltOnce)."
Class {
	#name : #CapturePlanTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
CapturePlanTest >> borrowingPlan [
	^ CapturePlan snapshotting: #() borrowing: #(cell) allocating: nil
]

{ #category : #fixture }
CapturePlanTest >> allocatingPlan [
	^ CapturePlan snapshotting: #() borrowing: nil allocating: #(growth)
]

{ #category : #fixture }
CapturePlanTest >> planUnder: aPlan [
	"aPlan as the under: argument receives it (ADR-013 §1): a literal array of Symbols written
	there is compiled to the capture-plan literal its standard form denotes (ADR-022 J row 3),
	which this answers as it is."
	^ aPlan
]

{ #category : #fixture }
CapturePlanTest >> quiescentLedgerCounts [
	"RuntimeDiagnostics ledgerCounts (§31) once they have held still across 1000 yields in a row
	(slice WS-K58). The counts are session-wide: every accepted actor message holds a child
	record until it settles, and every future and task until it does, so the children an earlier
	test leaves behind settle while a later test runs — the announcements SystemChangeNotifier
	has still to deliver after a test that installs and removes many methods among them. A
	baseline read once the ledger holds still leaves out what earlier tests left running. The
	wait is a polling loop that yields, like the conformance cases' waits, which both executors
	serve: the reference executor runs the other processes at each yield, the parallel one on its
	other workers as well. A ledger that has not held still within 200000 yields fails the test,
	saying so, rather than answering a baseline that is still moving (slice WS-K58b)."
	| var counts var still |
	counts := RuntimeDiagnostics ledgerCounts.
	still := 0.
	1 to: 200000 do: [ :i |
		| now |
		Processor yield.
		now := RuntimeDiagnostics ledgerCounts.
		now = counts
			ifTrue: [
				still := still + 1.
				still = 1000 ifTrue: [ ^ now ] ]
			ifFalse: [
				counts := now.
				still := 0 ] ].
	^ self fail: 'the ledger counts did not hold still for 1000 yields within 200000: '
		, counts printString
]

{ #category : #tests }
CapturePlanTest >> testALiteralPlanIsBuiltOnce [
	"ADR-022 J row 3 (slice WS-B8.1): a literal array of Symbols as the plan argument of an under:
	form compiles to the plan its standard form CapturePlan snapshotting: #( ... ) answers — equal
	to it, hashing and printing alike, its names merged, a completed value in the literal frame —,
	the same object at every evaluation, which the façades take as it is (asCapturePlan,
	asIndependentPlan and asStructuredPlanFor: answer it), so no plan is built at the
	establishment. A literal array anywhere else stays a LiteralArray, and so does one with an element
	that is not a Symbol, which the façade's conversion refuses as before."
	| plans plan |
	plans := (1 to: 2) collect: [ :each | self planUnder: #(counter total) ].
	plan := plans at: 1.
	self assert: (plan isKindOf: CapturePlan).
	self assert: plan == (plans at: 2).
	self assert: plan isValue.
	self assert: plan isReadOnly.
	self assert: (CapturePlan snapshotting: #(counter total)) equals: plan.
	self assert: (CapturePlan snapshotting: #(counter total)) hash equals: plan hash.
	self assert: #(total counter) asCapturePlan equals: plan.
	self assert: 'CapturePlan(#counter #total)' equals: plan printString.
	self assert: #(counter total) equals: plan snapshotting.
	self assert: plan snapshotting isReadOnly.
	self assert: (plan borrowing isEmpty and: [ plan allocating isEmpty ]).
	self deny: plan hasRequests.
	self deny: plan isEmpty.
	self assert: plan asCapturePlan == plan.
	self assert: plan asIndependentPlan == plan.
	#(#fork #forkAll #collection) do: [ :operation | self assert: (plan asStructuredPlanFor: operation) == plan ].
	self should: [ plan asStructuredPlanFor: #other ] raise: InvalidArgument.
	self assert: #admissible equals: (plan boundaryAssessmentFor: #child mode: #repeatedSharing).
	self assert: #(a b) equals: (self planUnder: #(a b a)) snapshotting.
	self assert: (self planUnder: #()) isEmpty.
	self assert: #() asCapturePlan equals: (self planUnder: #()).
	self assert: 'CapturePlan()' equals: (self planUnder: #()) printString.
	self assert: (self planUnder: #(1 2)) isArray.
	self assert: #(counter) isArray.
	self should: [ [ 1 ] futureUnder: #(1 2) ] raise: InvalidArgument
]

{ #category : #tests }
CapturePlanTest >> testShorthandAnswersThePlan [
	| plan |
	plan := #(counter total) asCapturePlan.
	self assert: (plan isKindOf: CapturePlan).
	self assert: plan isValue.
	self assert: (CapturePlan snapshotting: #(counter total)) equals: plan.
	self assert: #(counter total) equals: plan snapshotting.
	self assert: plan borrowing isEmpty.
	self assert: plan allocating isEmpty.
	self deny: plan isEmpty.
	self deny: plan hasRequests.
	self assert: plan asCapturePlan == plan.
	self assert: #() asCapturePlan isEmpty.
	self assert: (CapturePlan snapshotting: nil) equals: #() asCapturePlan.
	"The three-field constructor takes nil or an empty Array for an absent facet."
	self assert: (CapturePlan snapshotting: #(counter) borrowing: nil allocating: #()) equals: #(counter) asCapturePlan
]

{ #category : #tests }
CapturePlanTest >> testWhatIsNotAPlanIsInvalidArgument [
	self should: [ #(1 2) asCapturePlan ] raise: InvalidArgument.
	self should: [ #(counter 'total') asCapturePlan ] raise: InvalidArgument.
	self should: [ 3 asCapturePlan ] raise: InvalidArgument.
	self should: [ nil asCapturePlan ] raise: InvalidArgument.
	self should: [ (OrderedCollection with: #counter) asCapturePlan ] raise: InvalidArgument.
	self should: [ CapturePlan snapshotting: #counter ] raise: InvalidArgument.
	self should: [ CapturePlan snapshotting: 3 ] raise: InvalidArgument.
	self should: [ CapturePlan snapshotting: #() borrowing: 3 allocating: nil ] raise: InvalidArgument.
	self should: [ #(counter) asCapturePlan , 3 ] raise: InvalidArgument.
	self should: [ [ 1 ] futureUnder: 3 ] raise: InvalidArgument.
	self should: [ Task execute: [ 1 ] under: nil ] raise: InvalidArgument
]

{ #category : #tests }
CapturePlanTest >> testEqualityIsOverTheSetOfNames [
	"A plan names a set of cells (§6.8.6: a repeated name is the compatible repeated policy):
	order and repetition do not change it, and equal plans hash alike (§1.2)."
	self assert: #(a b) asCapturePlan equals: #(b a) asCapturePlan.
	self assert: #(a b) asCapturePlan hash equals: #(b a) asCapturePlan hash.
	self assert: #(a a b) asCapturePlan equals: #(a b) asCapturePlan.
	self assert: #(a b) equals: #(a a b) asCapturePlan snapshotting.
	self deny: #(a) asCapturePlan = #(b) asCapturePlan.
	self deny: #(a) asCapturePlan = #(a b) asCapturePlan.
	self deny: #() asCapturePlan = self borrowingPlan.
	self deny: self borrowingPlan = self allocatingPlan.
	"Values of different classes are never equal (§1.1): a plan is not its shorthand."
	self deny: #(a) asCapturePlan = #(a).
	self deny: #(a) = #(a) asCapturePlan
]

{ #category : #tests }
CapturePlanTest >> testCompositionMergesNamesAndConcatenatesRequests [
	| composed requests |
	composed := #(a b) asCapturePlan , #(b c).
	self assert: #(a b c) equals: composed snapshotting.
	self assert: #(a b c) asCapturePlan equals: composed.
	self assert: composed equals: #(a) asCapturePlan , #(b) asCapturePlan , #(c).
	self assert: #(c a b) asCapturePlan equals: composed.
	self assert: #(a) asCapturePlan equals: #(a) asCapturePlan , #().
	"Binary messages bind tighter than keywords: a composed plan needs no parentheses."
	self assert: 3 equals: ([ 3 ] futureUnder: #() asCapturePlan , #()) value.
	requests := (CapturePlan snapshotting: #(a) borrowing: #(x) allocating: nil)
		, (CapturePlan snapshotting: #(a b) borrowing: #(y) allocating: #(z)).
	self assert: #(a b) equals: requests snapshotting.
	self assert: #(x y) asArray equals: requests borrowing.
	self assert: #(z) asArray equals: requests allocating.
	self assert: requests hasRequests
]

{ #category : #tests }
CapturePlanTest >> testBuilderAnswersTheEqualPlan [
	| var kept plan |
	plan := CapturePlan build: [ :builder |
		kept := builder.
		builder snapshot: #a; snapshotAll: #(b a c); snapshot: #b ].
	self assert: #(a b c) equals: plan snapshotting.
	self assert: #(a b c) asCapturePlan equals: plan.
	self assert: #(a) asCapturePlan , #(b c) equals: plan.
	self assert: #() asCapturePlan equals: (CapturePlan build: [ :builder | builder ]).
	"The builder is owned by the building process and used only inside the block."
	self assert: kept isClosed.
	self assert: (([ kept snapshot: #d. 'accepted' ] on: Error do: [ :e | e return: e messageText ])
		includesSubstring: 'used only inside').
	self should: [ CapturePlan build: [ :builder | builder snapshot: 'd' ] ] raise: InvalidArgument.
	self should: [ CapturePlan build: [ :builder | builder snapshotAll: 3 ] ] raise: InvalidArgument.
	self assert: 'a CapturePlanBuilder (closed)' equals: kept printString
]

{ #category : #tests }
CapturePlanTest >> testPrintOnListsTheElements [
	self assert: 'CapturePlan(#counter #total)' equals: #(counter total) asCapturePlan printString.
	self assert: 'CapturePlan()' equals: #() asCapturePlan printString.
	self assert: 'CapturePlan(borrowing: #(#cell))' equals: self borrowingPlan printString.
	self assert: 'CapturePlan(allocating: #(#growth))' equals: self allocatingPlan printString.
	self
		assert: 'CapturePlan(#a borrowing: #(#x) allocating: #(#z))'
		equals: (CapturePlan snapshotting: #(a) borrowing: #(x) allocating: #(z)) printString
]

{ #category : #tests }
CapturePlanTest >> testPlansAreInertValues [
	"Creating, composing and holding a plan reads, grants and creates nothing (§6.8.6). A plan
	over a literal Array of Symbols holds read-only data only and may cross a boundary; since
	ADR-018 F.7 a composed or built plan holds read-only Arrays too (Array >> asReadOnlyCopy;
	ADR-013 open question 4), so a plan of names is a shareable constant however it was made,
	and no caller can change a facet under it."
	| literal composed built |
	literal := #(counter) asCapturePlan.
	self assert: literal isReadOnly.
	self assert: literal snapshotting isReadOnly.
	self assert: #admissible equals: (literal boundaryAssessmentFor: #child mode: #repeatedSharing).
	self assert: literal equals: [ literal ] future value.
	composed := literal , #(total).
	self assert: composed snapshotting isReadOnly.
	self assert: #admissible equals: (composed boundaryAssessmentFor: #child mode: #repeatedSharing).
	self assert: composed equals: [ composed ] future value.
	self should: [ composed snapshotting at: 1 put: #other ] raise: ImmutableError.
	self assert: #(counter total) equals: composed snapshotting.
	built := CapturePlan build: [ :plan | plan snapshot: #counter; snapshot: #total ].
	self assert: #admissible equals: (built boundaryAssessmentFor: #child mode: #repeatedSharing).
	self assert: (CapturePlan snapshotting: #() borrowing: (OrderedCollection with: #cell) allocating: nil) borrowing isReadOnly
]

{ #category : #tests }
CapturePlanTest >> testPlansComposedUnderASelectedLease [
	"WS-C5 (the integrator's decision on WS-F3.6's question 3; ADR-018 C.2): a plan is made in
	the creating process's own region whatever allocation domain is selected, as its requests
	are, so a holder of an allocation lease composes the plan of its descendants while it
	allocates under the lease (§4.22.11, §4.23.9) — with , from a request, with , from a plan, with
	CapturePlan build: — and the composed plan carries a collection's leases and borrows. A brace
	Array the program allocates under the lease is fresh storage of the destination, which may not
	hold a request from a lease: that store is refused with a BoundaryViolation saying to assemble
	the plan outside the lease selection."
	| region log |
	region := OwnedRegion create.
	log := SharedStorage size: 8 initial: nil.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority |
				| growth buffer ranges |
				growth := authority allocationNamed: #growth.
				buffer := growth allocateDuring: [ Array new: 4 ].
				ranges := growth temporaryDisjointRangesOf: buffer specifications: #(#(1 2) #(3 2)).
				growth allocateDuring: [
					| composed built answers |
					composed := (BorrowRequest exclusiveEach: ranges) , (AllocationRequest fromLease: growth named: #growth).
					built := CapturePlan build: [ :plan | plan exclusiveEach: ranges; allocate: #growth fromLease: growth ].
					log at: 1 put: composed = built.
					log at: 2 put: (#() asCapturePlan , (AllocationRequest fromLease: growth named: #growth)) allocating size.
					answers := #(1 2)
						parallelCollect: [ :i :each | (each allocationNamed: #growth) allocateDuring: [ buffer at: i * 2 put: i. i ] ]
						under: composed.
					log at: 3 put: answers = #(1 2) asArray.
					log at: 4 put: ([ { AllocationRequest fromLease: growth named: #growth }. #assembled ]
						on: BoundaryViolation
						do: [ :e | e return: (e messageText includesSubstring: 'outside the lease selection') ]) ].
				log at: 5 put: buffer = #(nil 1 nil 2) asArray.
				#done ]
			under: (AllocationRequest into: region named: #growth).
		scope join ].
	self assert: #(true 1 true true true) asArray equals: ((1 to: 5) collect: [ :i | log at: i ]) asArray
]

{ #category : #tests }
CapturePlanTest >> testIndependentOperationsTakeSnapshotEntriesOnly [
	"§4.21.2: allocation leases go to structured children only; §6.8.7: a planned future join
	does not authorize borrowing; §6.9.3: a safe callable rejects borrowed bindings and leases.
	Each independent operation rejects a plan with requests with InvalidCapture before
	acceptance: no child, no ledger record, the transfer receiver still unbound. The live child
	count is session-wide, so its baseline is read once the ledger holds still
	(quiescentLedgerCounts, slice WS-K58): read at once, it moved with the children earlier tests
	had left behind as they settled during the body, and the comparison depended on scheduling
	rather than on these operations."
	| var counter children receiver message |
	counter := 1.
	children := self quiescentLedgerCounts at: 1.
	receiver := TransferReceiver new.
	{ self borrowingPlan. self allocatingPlan } do: [ :plan |
		self should: [ [ 1 ] futureUnder: plan ] raise: InvalidCapture.
		self should: [ [ counter ] futureUnder: #(counter) asCapturePlan , plan ] raise: InvalidCapture.
		self should: [ [ TransferResult build: [ Array new: 1 ] ] futureTransferTo: receiver under: plan ] raise: InvalidCapture.
		self should: [ Task execute: [ 1 ] under: plan ] raise: InvalidCapture.
		self should: [ Task execute: [ TransferResult build: [ Array new: 1 ] ] transferTo: receiver under: plan ] raise: InvalidCapture.
		self should: [ [ 1 ] asSafeCallableUnder: plan ] raise: InvalidCapture.
		self should: [ Generator on: [ :yielder | yielder yield: 1 ] under: plan ] raise: InvalidCapture ].
	self assert: children equals: (RuntimeDiagnostics ledgerCounts at: 1).
	self assert: #pending equals: receiver state.
	message := [ [ 1 ] futureUnder: self borrowingPlan. nil ] on: InvalidCapture do: [ :e | e return: e messageText ].
	self assert: (message includesSubstring: 'structured operations').
	"The same operations accept the snapshot entries of a plan."
	self assert: 2 equals: ([ counter + 1 ] futureUnder: #(counter)) value.
	self assert: 2 equals: (Task execute: [ counter + 1 ] under: (CapturePlan build: [ :plan | plan snapshot: #counter ])) value.
	self assert: 2 equals: ([ counter + 1 ] asSafeCallableUnder: #(counter) asCapturePlan) value.
	self assert: 2 equals: ((Generator on: [ :yielder | yielder yield: counter + 1 ] under: #(counter)) inject: 0 into: [ :sum :each | sum + each ])
]

{ #category : #tests }
CapturePlanTest >> testTheFacetsForRestartOffers [
	"ADR-041 G: supervision is a facet like the others. It counts for equality and a composition keeps
	it. An operation that creates a child takes it (§19.12.8), also where the child offers nothing; a
	safe callable and a generator create none and refuse it before anything exists (§6.9.3)."
	| supervised names |
	names := #(total) asCapturePlan.
	supervised := CapturePlan supervised.
	self assert: supervised isSupervised.
	self deny: supervised isEmpty.
	self deny: supervised hasRequests.
	self assert: supervised answering isNil.
	self deny: names isSupervised.
	self assert: supervised equals: CapturePlan supervised.
	self deny: names , supervised = names.
	self assert: names , supervised equals: supervised , names.
	self assert: (names , supervised) printString equals: 'CapturePlan(#total supervised)'.
	self assert: 1 equals: ([ 1 ] futureUnder: supervised) value.
	self assert: 1 equals: (Task execute: [ 1 ] under: supervised) value.
	self assert: { 1. 2 } equals: (#(1 2) parallelCollect: [ :each | each ] under: supervised).
	self assert: 1 equals: (TaskScope run: [ :scope | (scope fork: [ 1 ] under: supervised) value ]).
	self should: [ [ 1 ] asSafeCallableUnder: supervised ] raise: InvalidCapture.
	self should: [ [ 1 ] privateSafeCallableUnder: supervised ] raise: InvalidCapture.
	self should: [ Generator on: [ :yielder | yielder yield: 1 ] under: supervised ] raise: InvalidCapture.
	self should: [ CapturePlan answering: #skip ] raise: InvalidArgument
]

{ #category : #tests }
CapturePlanTest >> testARequestRefusesWhatNoOperationCouldUse [
	"Where the program makes it. A Symbol names a variable, which is refused where the request is used (CapturePlan)."
	| footprint |
	footprint := OwnedRegion create control wholeRegionFootprint.
	self should: [ BorrowRequest exclusive: nil ] raise: InvalidFootprint.
	self should: [ BorrowRequest exclusiveEach: { footprint. 3 } ] raise: InvalidFootprint.
	self should: [ BorrowRequest exclusive: #() ] raise: InvalidFootprint.
	self should: [ BorrowRequest sequential: { footprint } ] raise: InvalidFootprint.
	self assert: 0 equals: (BorrowRequest exclusiveEach: #()) footprint size.
	self should: [ BorrowRequest exclusive: footprint delegation: #foo ] raise: InvalidArgument.
	self should: [ BorrowRequest mode: #shared footprint: footprint delegation: #none assignment: #single ] raise: InvalidArgument.
	self should: [ BorrowRequest mode: #readOnly footprint: footprint delegation: #none assignment: #all ] raise: InvalidArgument.
	self assert: footprint equals: (BorrowRequest exclusive: footprint delegation: #partition) footprint.
	self assert: #total equals: (BorrowRequest readOnly: #total) footprint
]
