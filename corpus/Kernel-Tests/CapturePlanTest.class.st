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
acceptance — no child, no bound receiver, no ledger record (§4.21.2, §6.8.7, §6.9.3)."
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
	"A value is never equal to an identity object (§1.1): a plan is not its shorthand."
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
	self assert: #(x y) equals: requests borrowing.
	self assert: #(z) equals: requests allocating.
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
	over a literal Array of Symbols holds read-only data only and may cross a boundary; a composed
	plan holds an Array its creating process owns, which its accessors never hand out."
	| literal composed names |
	literal := #(counter) asCapturePlan.
	self assert: literal isReadOnly.
	self assert: literal snapshotting isReadOnly.
	self assert: #admissible equals: (literal boundaryAssessmentFor: #child mode: #repeatedSharing).
	self assert: literal equals: [ literal ] future value.
	composed := literal , #(total).
	self assert: #inadmissible equals: (composed boundaryAssessmentFor: #child mode: #repeatedSharing).
	names := composed snapshotting.
	names at: 1 put: #other.
	self assert: #(counter total) equals: composed snapshotting
]

{ #category : #tests }
CapturePlanTest >> testIndependentOperationsTakeSnapshotEntriesOnly [
	"§4.21.2: allocation leases go to structured children only; §6.8.7: a planned future join
	does not authorize borrowing; §6.9.3: a safe callable rejects borrowed bindings and leases.
	Each independent operation rejects a plan with requests with InvalidCapture before
	acceptance: no child, no ledger record, the transfer receiver still unbound."
	| var counter children receiver message |
	counter := 1.
	children := RuntimeDiagnostics ledgerCounts at: 1.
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
